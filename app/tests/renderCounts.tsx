import { memo, Profiler, type ComponentType } from "react";

/** How often each part of the UI made with {@link counted} rendered, by its name. */
export const renders = new Map<string, number>();

/**
 * `Part`, counting under `name` each time anything in it renders; with `memo` if `Part` has it, so
 * that a render of its parent alone does not count.
 */
export function counted<Props extends object>(
  name: string,
  Part: ComponentType<Props>,
): ComponentType<Props> {
  const Counted = (props: Props) => (
    <Profiler id={name} onRender={() => renders.set(name, (renders.get(name) ?? 0) + 1)}>
      <Part {...props} />
    </Profiler>
  );
  const isMemo = (Part as { $$typeof?: symbol }).$$typeof === Symbol.for("react.memo");
  return isMemo ? (memo(Counted) as unknown as ComponentType<Props>) : Counted;
}
