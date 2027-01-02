import type { Object3D } from "three";

/** Makes `children` the children of `parent`, in their order; those it has already stay in it. */
export function arrange(parent: Object3D, children: readonly Object3D[]): void {
  if (
    children.length === parent.children.length &&
    children.every((child, index) => child === parent.children[index])
  ) {
    return;
  }
  const places = new Map(children.map((child, index) => [child, index]));
  for (const child of [...parent.children]) {
    if (!places.has(child)) {
      parent.remove(child);
    }
  }
  for (const child of children) {
    if (child.parent !== parent) {
      parent.add(child);
    }
  }
  parent.children.sort((one, other) => places.get(one)! - places.get(other)!);
}
