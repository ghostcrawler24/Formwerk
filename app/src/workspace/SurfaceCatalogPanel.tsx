import { memo, useMemo, useRef, useState } from "react";

import type {
  CadAttributeList,
  ObjectParameter,
  SuppliedCadAttribute,
} from "../backend/BackendClient";
import { useBackend } from "../backend/BackendContext";
import { useAction, useLayoutContract } from "../layout/contract";
import { PreviewPicture, type SurfacePreview } from "../preview";
import type { ChangeHandler } from "./Changes";
import { useCadAttributes } from "./FindSelectPanel";
import { valueOf } from "./ParameterForm";
import "./SurfaceCatalogPanel.css";
import "./AttributeList.css";

/** The id of the panel „Oberflächen-Katalog“ in the layout contract. */
export const SURFACE_CATALOG_PANEL = "surface-catalog";

/** Title of the panel „Oberflächen-Katalog“. */
export const SURFACE_CATALOG_TITLE = "Oberflächen-Katalog";

/** The Undo Step of „Übernehmen“. */
const TAKE_SURFACE = "Oberfläche übernehmen";

/**
 * The panel „Oberflächen-Katalog“ (#189): the Surfaces Formwerk supplies (the `supplied`
 * entries of the Surfaces from `cadAttributes`, data of the core, never of the project), each
 * with its name and its preview as a sphere like in the lists to choose from (#186), with a
 * search field over the names. A click chooses one; „Übernehmen“, greyed out until then,
 * creates it as a new Surface of the project with all its values, one `changeCadAttributes`
 * with the Undo Step „Oberfläche übernehmen“, whose answer goes to `handleChange`. From then
 * on it is an ordinary entry of `cad/surfaces.json`, which every list of Surfaces offers.
 *
 * It offers the command „Oberflächen-Katalog“ in the menu „Attribute“, which shows the panel
 * (and its side, if hidden); the Surface editor reaches it through its button „Katalog“.
 */
export const SurfaceCatalogPanel = memo(function SurfaceCatalogPanel({
  handleChange,
}: {
  handleChange: ChangeHandler;
}) {
  const backend = useBackend();
  const contract = useLayoutContract();
  useAction({
    id: SURFACE_CATALOG_PANEL,
    label: SURFACE_CATALOG_TITLE,
    menu: "attributes",
    title: "Oberflächen-Katalog: mitgelieferte Oberflächen ins Projekt übernehmen",
    run: () => contract.showPanel(SURFACE_CATALOG_PANEL),
  });
  const attributes = useCadAttributes();
  const catalogue = useMemo(() => catalogueOf(attributes), [attributes]);
  const [search, setSearch] = useState("");
  const [chosen, setChosen] = useState<string | null>(null);
  const sending = useRef(false);
  const needle = search.trim().toLowerCase();
  const shown = catalogue.filter((surface) => surface.name.toLowerCase().includes(needle));
  const taken = shown.find((surface) => surface.name === chosen) ?? null;

  async function take(surface: SuppliedCadAttribute) {
    if (sending.current) {
      return;
    }
    sending.current = true;
    try {
      handleChange(
        await backend.changeCadAttributes(
          [
            {
              action: "create",
              kind: "surface",
              settings: surface.values.map(({ key, value }) => ({ key, value })),
            },
          ],
          TAKE_SURFACE,
        ),
      );
    } finally {
      sending.current = false;
    }
  }

  return (
    <div className="surface-catalog">
      <input
        className="field-input"
        type="search"
        aria-label="Katalog durchsuchen"
        placeholder="Suchen"
        value={search}
        onChange={(event) => setSearch(event.target.value)}
      />
      <ul className="attribute-list surface-catalog-list" role="listbox" aria-label="Oberflächen">
        {shown.map((surface) => (
          <li
            key={surface.name}
            role="option"
            aria-selected={surface.name === chosen}
            className="attribute-item surface-catalog-item"
            onClick={() => setChosen(surface.name)}
          >
            <PreviewPicture preview={previewOf(surface.values)} />
            <span className="attribute-name">{surface.name}</span>
          </li>
        ))}
      </ul>
      <button
        type="button"
        className="btn"
        disabled={taken === null}
        onClick={() => {
          if (taken !== null) {
            void take(taken);
          }
        }}
      >
        Übernehmen
      </button>
    </div>
  );
});

/** The Surfaces of the catalogue: the supplied entries of the Surfaces in `attributes`. */
function catalogueOf(attributes: readonly CadAttributeList[]): readonly SuppliedCadAttribute[] {
  return attributes.find((list) => list.kind === "surface")?.supplied ?? [];
}

/** The preview of a Surface of the catalogue with `values`; it has no ID yet. */
function previewOf(values: readonly ObjectParameter[]): SurfacePreview {
  const text = (key: string) => {
    const value = valueOf(values, key)?.value;
    return typeof value === "string" ? value : null;
  };
  return {
    kind: "surface",
    surfaceId: "",
    color: text("color") ?? "#000000",
    texture: text("texture"),
  };
}
