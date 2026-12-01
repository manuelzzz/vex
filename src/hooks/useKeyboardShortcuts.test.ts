import { describe, expect, it } from "vitest";
import { isGlobalShortcutEvent } from "./useKeyboardShortcuts";

function makeKeyEvent(
  key: string,
  opts: Partial<Pick<KeyboardEvent, "metaKey" | "ctrlKey" | "shiftKey" | "altKey">> = {}
): KeyboardEvent {
  return {
    key,
    metaKey: false,
    ctrlKey: false,
    shiftKey: false,
    altKey: false,
    ...opts,
  } as KeyboardEvent;
}

describe("isGlobalShortcutEvent", () => {
  it("matches Cmd/Ctrl + N/W/B/K///1..9", () => {
    expect(isGlobalShortcutEvent(makeKeyEvent("n", { metaKey: true }))).toBe(true);
    expect(isGlobalShortcutEvent(makeKeyEvent("k", { ctrlKey: true }))).toBe(true);
    expect(isGlobalShortcutEvent(makeKeyEvent("9", { metaKey: true }))).toBe(true);
    expect(isGlobalShortcutEvent(makeKeyEvent("/", { metaKey: true }))).toBe(true);
  });

  it("matches Cmd/Ctrl + Shift + M", () => {
    expect(
      isGlobalShortcutEvent(makeKeyEvent("M", { metaKey: true, shiftKey: true }))
    ).toBe(true);
    expect(
      isGlobalShortcutEvent(makeKeyEvent("N", { metaKey: true, shiftKey: true }))
    ).toBe(false);
  });

  it("ignores plain keys or Alt-modified keys", () => {
    expect(isGlobalShortcutEvent(makeKeyEvent("n"))).toBe(false);
    expect(
      isGlobalShortcutEvent(makeKeyEvent("n", { metaKey: true, altKey: true }))
    ).toBe(false);
  });
});
