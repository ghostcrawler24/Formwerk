import type { ComponentProps, KeyboardEvent } from "react";

/**
 * A text input (`field-input`) that takes what is typed on Enter (`onEnter`) and on leaving
 * the field (`onLeave`), and takes it back on Escape (`onEscape`). It does only what it has a
 * handler for: without `onEnter` Enter stays with the form around it, without `onLeave` leaving
 * the field takes nothing. Enter and Escape with a handler do nothing else in the browser. Any
 * other key (and those two without a handler) goes to `onKeyDown`. The rest is an ordinary
 * `<input>`, the value and what is typed are the caller's.
 */
export function CommitInput({
  className,
  onEnter,
  onLeave,
  onEscape,
  onKeyDown,
  ...input
}: Omit<ComponentProps<"input">, "onBlur" | "type"> & {
  onEnter?: () => void;
  onLeave?: () => void;
  onEscape?: () => void;
}) {
  const handleKey = (event: KeyboardEvent<HTMLInputElement>) => {
    if (event.key === "Enter" && onEnter !== undefined) {
      event.preventDefault();
      onEnter();
    } else if (event.key === "Escape" && onEscape !== undefined) {
      event.preventDefault();
      onEscape();
    } else {
      onKeyDown?.(event);
    }
  };
  return (
    <input
      {...input}
      className={className === undefined ? "field-input" : `field-input ${className}`}
      type="text"
      onBlur={onLeave}
      onKeyDown={handleKey}
    />
  );
}
