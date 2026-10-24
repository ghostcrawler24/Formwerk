//! The JSON Schema of a tool's input, made from the specta type that serde reads the input
//! with: the schema the AI gets and the types the orchestrator reads cannot drift apart. The
//! doc comments of the types, fields and variants become the `description`s.
//!
//! It covers what the input types of the orchestrator use: structs, the serde enum
//! representations, lists (with a fixed length for `[f64; 2]`), `Option` and named types,
//! which go to `$defs` and are referenced, so a recursive type (a parameter value with
//! rows) works.

use serde_json::{Map, Value, json};
use specta::datatype::{
    DataType, EnumRepr, EnumType, EnumVariant, EnumVariants, LiteralType, NamedFields,
    PrimitiveType, StructFields,
};
use specta::{NamedType, TypeCollection};

/// The JSON Schema of `T`, with the named types it uses under `$defs`.
pub(crate) fn json_schema<T: NamedType>() -> Value {
    let mut types = TypeCollection::default();
    let root = T::definition_named_data_type(&mut types);
    let mut schema = Schema {
        types: &types,
        defs: Map::new(),
    };
    let mut value = schema.of(&root.inner);
    describe(&mut value, root.docs());
    if !schema.defs.is_empty() {
        value["$defs"] = Value::Object(schema.defs);
    }
    value
}

/// Builds the schema of one type, collecting the named types it references.
struct Schema<'a> {
    types: &'a TypeCollection,
    defs: Map<String, Value>,
}

impl Schema<'_> {
    fn of(&mut self, data_type: &DataType) -> Value {
        match data_type {
            DataType::Any | DataType::Unknown | DataType::Generic(_) => json!({}),
            DataType::Primitive(primitive) => primitive_schema(primitive),
            DataType::Literal(literal) => literal_schema(literal),
            DataType::List(list) => {
                let mut schema = json!({ "type": "array", "items": self.of(list.ty()) });
                if let Some(length) = list.length() {
                    schema["minItems"] = json!(length);
                    schema["maxItems"] = json!(length);
                }
                schema
            }
            DataType::Map(map) => {
                json!({ "type": "object", "additionalProperties": self.of(map.value_ty()) })
            }
            DataType::Nullable(inner) => {
                json!({ "anyOf": [self.of(inner), { "type": "null" }] })
            }
            DataType::Struct(structure) => self.fields(structure.fields()),
            DataType::Enum(enumeration) => self.enumeration(enumeration),
            DataType::Tuple(tuple) => match tuple.elements().as_slice() {
                [] => json!({ "type": "null" }),
                elements => {
                    let items: Vec<Value> =
                        elements.iter().map(|element| self.of(element)).collect();
                    json!({
                        "type": "array",
                        "prefixItems": items,
                        "minItems": items.len(),
                        "maxItems": items.len(),
                    })
                }
            },
            DataType::Reference(reference) => {
                let name = reference.name().to_string();
                if !self.defs.contains_key(&name) {
                    // A placeholder first, so a type that references itself ends here.
                    self.defs.insert(name.clone(), Value::Null);
                    let mut definition = json!({});
                    if let Some(named) = self.types.get(reference.sid()) {
                        definition = self.of(&named.inner);
                        describe(&mut definition, named.docs());
                    }
                    self.defs.insert(name.clone(), definition);
                }
                json!({ "$ref": format!("#/$defs/{name}") })
            }
        }
    }

    /// The fields of a struct or of a struct variant.
    fn fields(&mut self, fields: &StructFields) -> Value {
        match fields {
            StructFields::Unit => json!({ "type": "null" }),
            StructFields::Unnamed(unnamed) => match unnamed.fields().as_slice() {
                [field] => field.ty().map_or_else(|| json!({}), |ty| self.of(ty)),
                fields => {
                    let items: Vec<Value> = fields
                        .iter()
                        .filter_map(|field| field.ty())
                        .map(|ty| self.of(ty))
                        .collect();
                    json!({ "type": "array", "prefixItems": items })
                }
            },
            StructFields::Named(named) => self.object(named),
        }
    }

    /// An object with the properties of `named`: a field is required unless it is optional
    /// (`#[serde(default)]`, `#[specta(optional)]`) or may be `null`, which serde reads as
    /// left out.
    fn object(&mut self, named: &NamedFields) -> Value {
        let mut properties = Map::new();
        let mut required = Vec::new();
        self.properties(named, &mut properties, &mut required);
        let mut object = json!({ "type": "object", "properties": properties });
        if !required.is_empty() {
            object["required"] = json!(required);
        }
        object
    }

    /// Adds the fields of `named` to `properties` and `required`.
    fn properties(
        &mut self,
        named: &NamedFields,
        properties: &mut Map<String, Value>,
        required: &mut Vec<String>,
    ) {
        for (name, field) in named.fields() {
            let Some(ty) = field.ty() else {
                continue;
            };
            let mut schema = self.of(ty);
            describe(&mut schema, field.docs());
            if !field.optional() && !matches!(ty, DataType::Nullable(_)) {
                required.push(name.to_string());
            }
            properties.insert(name.to_string(), schema);
        }
    }

    fn enumeration(&mut self, enumeration: &EnumType) -> Value {
        let variants: Vec<(&str, &EnumVariant)> = enumeration
            .variants()
            .iter()
            .filter(|(_, variant)| !variant.skip())
            .map(|(name, variant)| (name.as_ref(), variant))
            .collect();
        let all_unit = variants
            .iter()
            .all(|(_, variant)| matches!(variant.inner(), EnumVariants::Unit));
        if all_unit && matches!(enumeration.repr(), EnumRepr::External) {
            let names: Vec<&str> = variants.iter().map(|(name, _)| *name).collect();
            return json!({ "type": "string", "enum": names });
        }
        let schemas: Vec<Value> = variants
            .into_iter()
            .map(|(name, variant)| {
                let mut schema = self.variant(enumeration.repr(), name, variant);
                describe(&mut schema, variant.docs());
                schema
            })
            .collect();
        // Untagged, serde takes the first variant that fits, which may fit another too.
        match enumeration.repr() {
            EnumRepr::Untagged => json!({ "anyOf": schemas }),
            _ => json!({ "oneOf": schemas }),
        }
    }

    /// The variant `name` in the serde representation `repr`.
    fn variant(&mut self, repr: &EnumRepr, name: &str, variant: &EnumVariant) -> Value {
        let content = |schema: &mut Self| match variant.inner() {
            EnumVariants::Unit => json!({ "type": "null" }),
            EnumVariants::Named(named) => schema.object(named),
            EnumVariants::Unnamed(unnamed) => {
                schema.fields(&StructFields::Unnamed(unnamed.clone()))
            }
        };
        match repr {
            EnumRepr::Untagged => content(self),
            EnumRepr::External => match variant.inner() {
                EnumVariants::Unit => json!({ "const": name }),
                _ => json!({
                    "type": "object",
                    "properties": { name: content(self) },
                    "required": [name],
                }),
            },
            EnumRepr::Adjacent { tag, content: key } => {
                let mut object = json!({
                    "type": "object",
                    "properties": { tag.as_ref(): { "const": name } },
                    "required": [tag.as_ref()],
                });
                if !matches!(variant.inner(), EnumVariants::Unit) {
                    object["properties"][key.as_ref()] = content(self);
                    object["required"] = json!([tag.as_ref(), key.as_ref()]);
                }
                object
            }
            EnumRepr::Internal { tag } => {
                // The tag stands beside the fields: those of a struct variant, or those of
                // the struct a newtype variant wraps.
                let mut properties = Map::new();
                properties.insert(tag.to_string(), json!({ "const": name }));
                let mut required = vec![tag.to_string()];
                match variant.inner() {
                    EnumVariants::Unit => {}
                    EnumVariants::Named(named) => {
                        self.properties(named, &mut properties, &mut required);
                    }
                    EnumVariants::Unnamed(unnamed) => {
                        let wrapped = unnamed.fields().first().and_then(|field| field.ty());
                        if let Some(named) = wrapped.and_then(|ty| self.struct_fields(ty)) {
                            self.properties(&named, &mut properties, &mut required);
                        }
                    }
                }
                json!({ "type": "object", "properties": properties, "required": required })
            }
        }
    }

    /// The named fields of the struct `data_type` is or references.
    fn struct_fields(&self, data_type: &DataType) -> Option<NamedFields> {
        let data_type = match data_type {
            DataType::Reference(reference) => &self.types.get(reference.sid())?.inner,
            other => other,
        };
        match data_type {
            DataType::Struct(structure) => match structure.fields() {
                StructFields::Named(named) => Some(named.clone()),
                _ => None,
            },
            _ => None,
        }
    }
}

fn primitive_schema(primitive: &PrimitiveType) -> Value {
    match primitive {
        PrimitiveType::i8
        | PrimitiveType::i16
        | PrimitiveType::i32
        | PrimitiveType::i64
        | PrimitiveType::i128
        | PrimitiveType::isize => json!({ "type": "integer" }),
        PrimitiveType::u8
        | PrimitiveType::u16
        | PrimitiveType::u32
        | PrimitiveType::u64
        | PrimitiveType::u128
        | PrimitiveType::usize => json!({ "type": "integer", "minimum": 0 }),
        PrimitiveType::f32 | PrimitiveType::f64 => json!({ "type": "number" }),
        PrimitiveType::bool => json!({ "type": "boolean" }),
        PrimitiveType::char | PrimitiveType::String => json!({ "type": "string" }),
    }
}

fn literal_schema(literal: &LiteralType) -> Value {
    match literal {
        LiteralType::i8(value) => json!({ "const": value }),
        LiteralType::i16(value) => json!({ "const": value }),
        LiteralType::i32(value) => json!({ "const": value }),
        LiteralType::u8(value) => json!({ "const": value }),
        LiteralType::u16(value) => json!({ "const": value }),
        LiteralType::u32(value) => json!({ "const": value }),
        LiteralType::f32(value) => json!({ "const": value }),
        LiteralType::f64(value) => json!({ "const": value }),
        LiteralType::bool(value) => json!({ "const": value }),
        LiteralType::String(value) => json!({ "const": value }),
        LiteralType::char(value) => json!({ "const": value.to_string() }),
        _ => json!({ "type": "null" }),
    }
}

/// Gives `schema` the doc comment `docs` as its description, on one line, if there is one.
fn describe(schema: &mut Value, docs: &str) {
    let docs = docs.split_whitespace().collect::<Vec<_>>().join(" ");
    if !docs.is_empty()
        && let Some(object) = schema.as_object_mut()
    {
        object.insert("description".to_string(), json!(docs));
    }
}
