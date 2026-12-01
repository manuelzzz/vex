import { beforeEach, describe, expect, it } from "vitest";
import { inferProviderFromCmd, useVexStore } from "./useVexStore";

describe("useVexStore", () => {
  beforeEach(() => {
    useVexStore.setState({
      repos: [],
      selectedRepoId: null,
      agents: [],
      toasts: [],
    });
    useVexStore.getState().resetProviderUsage();
  });

  it("infers provider IDs from shell commands", () => {
    expect(inferProviderFromCmd("claude")).toBe("claude");
    expect(inferProviderFromCmd("gemini --help")).toBe("gemini");
    expect(inferProviderFromCmd("agy")).toBe("agy");
    expect(inferProviderFromCmd("aider")).toBe("aider");
    expect(inferProviderFromCmd("codex")).toBe("custom");
    expect(inferProviderFromCmd("")).toBeNull();
  });

  it("manages snippets CRUD", () => {
    const initialCount = useVexStore.getState().snippets.length;
    useVexStore.getState().addSnippet("Test Snippet", "Run all tests");
    const added = useVexStore.getState().snippets[initialCount];
    expect(added.title).toBe("Test Snippet");

    useVexStore.getState().updateSnippet(added.id, "Updated", "Run vitest");
    expect(
      useVexStore.getState().snippets.find((s) => s.id === added.id)?.title
    ).toBe("Updated");

    useVexStore.getState().deleteSnippet(added.id);
    expect(useVexStore.getState().snippets).toHaveLength(initialCount);
  });

  it("updates provider quota limits and toasts", () => {
    useVexStore.getState().setProviderQuotaLimit("claude", 120);
    expect(useVexStore.getState().providerUsage.claude.quotaLimit).toBe(120);

    useVexStore.getState().notify("info", "Hello Vex");
    expect(useVexStore.getState().toasts).toHaveLength(1);
    const id = useVexStore.getState().toasts[0].id;
    useVexStore.getState().dismissToast(id);
    expect(useVexStore.getState().toasts).toHaveLength(0);
  });
});
