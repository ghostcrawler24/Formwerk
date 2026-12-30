//! The field table of a Component Kind stands once (M26, #496), at Seam A (ADR 0001):
//! reading one field of a component does not build the whole table again. A table has
//! several allocations per field, so reading a field makes far fewer than the kind has
//! fields. The allocator of this test program counts them per thread.

use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;

use project_kernel::{ComponentKind, component_module, load_project};
use serde_json::json;

#[path = "../../../tests/support/project_fixture.rs"]
mod project_fixture;
use project_fixture::ProjectFixture;

thread_local! {
    static ALLOCATIONS: Cell<usize> = const { Cell::new(0) };
}

struct Counting;

// SAFETY: every call goes on to the allocator of the system unchanged.
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        // A thread that ends may allocate after its counter is gone.
        let _ = ALLOCATIONS.try_with(|count| count.set(count.get() + 1));
        unsafe { System.alloc(layout) }
    }

    unsafe fn dealloc(&self, pointer: *mut u8, layout: Layout) {
        unsafe { System.dealloc(pointer, layout) }
    }
}

#[global_allocator]
static ALLOCATOR: Counting = Counting;

#[test]
fn reading_a_field_does_not_build_the_table_of_its_kind() {
    let fixture = ProjectFixture::new();
    let snapshot = load_project(fixture.path()).unwrap();
    for (kind, key) in [
        (ComponentKind::Wall, "inclination"),
        (ComponentKind::Slab, "baseOffset"),
        (ComponentKind::Window, "installationGap"),
        (ComponentKind::Door, "installationGap"),
        (ComponentKind::Stair, "baseOffset"),
    ] {
        let module = component_module(&kind).unwrap();
        let record = json!({ "type": kind.record_text(), "parameters": { key: 0.5 } });
        let fields = module.parameter_list().unwrap().len();
        // The first read may build the table.
        let first = module.read(&snapshot, &record, key);
        let before = ALLOCATIONS.get();

        let value = module.read(&snapshot, &record, key);

        let allocations = ALLOCATIONS.get() - before;
        assert!(value.is_some(), "{kind:?}");
        assert_eq!(value, first, "{kind:?}");
        assert!(
            allocations < fields,
            "{kind:?}: {allocations} allocations to read one of {fields} fields"
        );
    }
}
