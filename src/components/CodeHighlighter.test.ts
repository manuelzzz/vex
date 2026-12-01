import { describe, expect, it } from "vitest";
import {
  detectLanguageFromPath,
  splitTokensByLine,
  tokenizeCode,
} from "./CodeHighlighter";

describe("CodeHighlighter", () => {
  it("detects languages from file extensions and markdown tags", () => {
    expect(detectLanguageFromPath("src/App.tsx")).toBe("ts");
    expect(detectLanguageFromPath("src-tauri/src/pty.rs")).toBe("rust");
    expect(detectLanguageFromPath("package.json")).toBe("json");
    expect(detectLanguageFromPath("python")).toBe("python");
    expect(detectLanguageFromPath("README.txt")).toBe("text");
  });

  it("tokenizes TypeScript keywords, strings, and comments while preserving text", () => {
    const code = 'const x = "hello"; // note';
    const tokens = tokenizeCode(code, "ts");
    expect(tokens.map((t) => t.value).join("")).toBe(code);
    expect(tokens.some((t) => t.type === "keyword" && t.value === "const")).toBe(true);
    expect(tokens.some((t) => t.type === "string" && t.value === '"hello"')).toBe(true);
    expect(tokens.some((t) => t.type === "comment")).toBe(true);
  });

  it("splits multi-line tokens across lines accurately", () => {
    const code = "fn main() {\n  let a = 1;\n}";
    const lines = splitTokensByLine(tokenizeCode(code, "rust"));
    expect(lines).toHaveLength(3);
    expect(lines[0].map((t) => t.value).join("")).toBe("fn main() {");
    expect(lines[2].map((t) => t.value).join("")).toBe("}");
  });
});
