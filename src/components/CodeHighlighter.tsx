import { Fragment } from "react";

type TokenType =
  | "plain"
  | "comment"
  | "string"
  | "keyword"
  | "type"
  | "number"
  | "boolean"
  | "function"
  | "operator"
  | "tag";

interface Token {
  type: TokenType;
  value: string;
}

const TOKEN_CLASSES: Record<TokenType, string> = {
  plain: "text-zinc-200",
  comment: "text-zinc-500 italic",
  string: "text-emerald-300",
  keyword: "text-indigo-400 font-medium",
  type: "text-amber-300",
  number: "text-orange-300",
  boolean: "text-sky-300",
  function: "text-sky-200",
  operator: "text-zinc-400",
  tag: "text-rose-300",
};

interface LanguageSpec {
  keywords: Set<string>;
  types: Set<string>;
  booleans: Set<string>;
  lineComment?: string;
  hashComment?: boolean;
  blockComment?: boolean;
  isMarkup?: boolean;
  isJson?: boolean;
}

const JS_TS_KEYWORDS = new Set([
  "import",
  "export",
  "from",
  "default",
  "as",
  "const",
  "let",
  "var",
  "function",
  "return",
  "if",
  "else",
  "switch",
  "case",
  "break",
  "continue",
  "for",
  "while",
  "do",
  "of",
  "in",
  "try",
  "catch",
  "finally",
  "throw",
  "new",
  "class",
  "extends",
  "implements",
  "interface",
  "type",
  "enum",
  "async",
  "await",
  "yield",
  "typeof",
  "keyof",
  "readonly",
  "private",
  "public",
  "protected",
  "static",
  "void",
]);

const JS_TS_TYPES = new Set([
  "string",
  "number",
  "boolean",
  "unknown",
  "never",
  "any",
  "object",
  "Promise",
  "Record",
  "Partial",
  "Array",
  "Set",
  "Map",
  "ReactNode",
  "HTMLElement",
  "Error",
]);

const RUST_KEYWORDS = new Set([
  "fn",
  "let",
  "mut",
  "const",
  "static",
  "pub",
  "mod",
  "use",
  "crate",
  "super",
  "self",
  "Self",
  "struct",
  "enum",
  "trait",
  "impl",
  "for",
  "in",
  "while",
  "loop",
  "if",
  "else",
  "match",
  "return",
  "break",
  "continue",
  "async",
  "await",
  "move",
  "ref",
  "type",
  "where",
  "unsafe",
  "as",
  "dyn",
]);

const RUST_TYPES = new Set([
  "String",
  "str",
  "usize",
  "isize",
  "u8",
  "u16",
  "u32",
  "u64",
  "i8",
  "i16",
  "i32",
  "i64",
  "f32",
  "f64",
  "bool",
  "Result",
  "Option",
  "Vec",
  "HashMap",
  "Path",
  "PathBuf",
  "Arc",
  "Mutex",
  "Ok",
  "Err",
  "Some",
  "None",
]);

const PYTHON_KEYWORDS = new Set([
  "def",
  "class",
  "return",
  "if",
  "elif",
  "else",
  "for",
  "while",
  "in",
  "not",
  "and",
  "or",
  "is",
  "import",
  "from",
  "as",
  "try",
  "except",
  "finally",
  "raise",
  "with",
  "yield",
  "lambda",
  "pass",
  "break",
  "continue",
  "async",
  "await",
]);

const SHELL_KEYWORDS = new Set([
  "if",
  "then",
  "else",
  "elif",
  "fi",
  "for",
  "in",
  "do",
  "done",
  "while",
  "case",
  "esac",
  "function",
  "export",
  "local",
  "return",
  "exit",
  "echo",
  "cd",
  "npm",
  "cargo",
  "git",
]);

const GO_KEYWORDS = new Set([
  "package",
  "import",
  "func",
  "return",
  "var",
  "const",
  "type",
  "struct",
  "interface",
  "if",
  "else",
  "for",
  "range",
  "switch",
  "case",
  "default",
  "go",
  "defer",
  "select",
  "chan",
  "map",
]);

const COMMON_BOOLEANS = new Set([
  "true",
  "false",
  "null",
  "undefined",
  "None",
  "True",
  "False",
  "nil",
]);

export function detectLanguageFromPath(pathOrLang: string): string {
  const lower = pathOrLang.toLowerCase().trim();
  const ext = lower.includes(".") ? lower.split(".").pop() ?? lower : lower;

  switch (ext) {
    case "ts":
    case "tsx":
    case "mts":
      return "ts";
    case "js":
    case "jsx":
    case "mjs":
    case "cjs":
      return "js";
    case "rs":
    case "rust":
      return "rust";
    case "py":
    case "python":
      return "python";
    case "json":
    case "jsonc":
      return "json";
    case "css":
    case "scss":
      return "css";
    case "html":
    case "htm":
    case "xml":
    case "svg":
      return "html";
    case "sh":
    case "bash":
    case "zsh":
    case "shell":
      return "shell";
    case "toml":
    case "yaml":
    case "yml":
      return "toml";
    case "go":
      return "go";
    default:
      return "text";
  }
}

function getLanguageSpec(lang: string): LanguageSpec {
  switch (lang) {
    case "ts":
    case "js":
      return {
        keywords: JS_TS_KEYWORDS,
        types: JS_TS_TYPES,
        booleans: COMMON_BOOLEANS,
        lineComment: "//",
        blockComment: true,
      };
    case "rust":
      return {
        keywords: RUST_KEYWORDS,
        types: RUST_TYPES,
        booleans: COMMON_BOOLEANS,
        lineComment: "//",
        blockComment: true,
      };
    case "python":
      return {
        keywords: PYTHON_KEYWORDS,
        types: new Set(["str", "int", "float", "bool", "list", "dict", "set"]),
        booleans: COMMON_BOOLEANS,
        hashComment: true,
      };
    case "go":
      return {
        keywords: GO_KEYWORDS,
        types: new Set(["string", "int", "int64", "bool", "error", "byte"]),
        booleans: COMMON_BOOLEANS,
        lineComment: "//",
        blockComment: true,
      };
    case "shell":
      return {
        keywords: SHELL_KEYWORDS,
        types: new Set(),
        booleans: COMMON_BOOLEANS,
        hashComment: true,
      };
    case "toml":
      return {
        keywords: new Set(),
        types: new Set(),
        booleans: COMMON_BOOLEANS,
        hashComment: true,
      };
    case "json":
      return {
        keywords: new Set(),
        types: new Set(),
        booleans: COMMON_BOOLEANS,
        isJson: true,
      };
    case "css":
      return {
        keywords: new Set(["@import", "@layer", "@media", "@keyframes", "important"]),
        types: new Set(),
        booleans: new Set(),
        blockComment: true,
      };
    case "html":
      return {
        keywords: new Set(),
        types: new Set(),
        booleans: new Set(),
        isMarkup: true,
      };
    default:
      return {
        keywords: new Set(),
        types: new Set(),
        booleans: new Set(),
      };
  }
}

/**
 * Tokenizes source code into syntax-colored spans.
 * Preserves all newlines and whitespace so line numbers stay aligned.
 */
export function tokenizeCode(code: string, langInput: string): Token[] {
  const lang = detectLanguageFromPath(langInput);
  if (lang === "text") {
    return [{ type: "plain", value: code }];
  }

  const spec = getLanguageSpec(lang);
  const tokens: Token[] = [];
  let i = 0;
  const len = code.length;

  const push = (type: TokenType, value: string) => {
    if (!value) return;
    const prev = tokens[tokens.length - 1];
    if (prev && prev.type === type) {
      prev.value += value;
    } else {
      tokens.push({ type, value });
    }
  };

  while (i < len) {
    const ch = code[i];

    // Line comments (//)
    if (spec.lineComment && code.startsWith(spec.lineComment, i)) {
      const end = code.indexOf("\n", i);
      const slice = end === -1 ? code.slice(i) : code.slice(i, end);
      push("comment", slice);
      i += slice.length;
      continue;
    }

    // Hash comments (#)
    if (spec.hashComment && ch === "#") {
      const end = code.indexOf("\n", i);
      const slice = end === -1 ? code.slice(i) : code.slice(i, end);
      push("comment", slice);
      i += slice.length;
      continue;
    }

    // Block comments (/* ... */)
    if (spec.blockComment && code.startsWith("/*", i)) {
      const end = code.indexOf("*/", i + 2);
      const slice = end === -1 ? code.slice(i) : code.slice(i, end + 2);
      push("comment", slice);
      i += slice.length;
      continue;
    }

    // HTML comments (<!-- ... -->)
    if (spec.isMarkup && code.startsWith("<!--", i)) {
      const end = code.indexOf("-->", i + 4);
      const slice = end === -1 ? code.slice(i) : code.slice(i, end + 3);
      push("comment", slice);
      i += slice.length;
      continue;
    }

    // Markup tags (<tag ...>)
    if (spec.isMarkup && ch === "<") {
      const match = code.slice(i).match(/^<\/?[A-Za-z0-9:_-]+/);
      if (match) {
        push("tag", match[0]);
        i += match[0].length;
        continue;
      }
    }

    // Strings ("...", '...', `...`)
    if (ch === '"' || ch === "'" || (ch === "`" && !spec.isJson)) {
      const quote = ch;
      let j = i + 1;
      while (j < len) {
        if (code[j] === "\\") {
          j += 2;
          continue;
        }
        if (code[j] === quote) {
          j++;
          break;
        }
        if (quote !== "`" && code[j] === "\n") {
          break;
        }
        j++;
      }
      const strVal = code.slice(i, j);
      // Highlight JSON object keys distinctly
      if (spec.isJson && code.slice(j).trimStart().startsWith(":")) {
        push("type", strVal);
      } else {
        push("string", strVal);
      }
      i = j;
      continue;
    }

    // Numbers
    if (/[0-9]/.test(ch) && (i === 0 || !/[A-Za-z0-9_]/.test(code[i - 1]))) {
      const numMatch = code.slice(i).match(/^(0x[0-9a-fA-F_]+|[0-9][0-9_]*(\.[0-9_]+)?)/);
      if (numMatch) {
        push("number", numMatch[0]);
        i += numMatch[0].length;
        continue;
      }
    }

    // Identifiers / keywords / types / function calls
    if (/[A-Za-z_@$]/.test(ch)) {
      const idMatch = code.slice(i).match(/^[A-Za-z_@$][A-Za-z0-9_-]*/);
      if (idMatch) {
        const word = idMatch[0];
        const after = code[i + word.length];
        if (spec.keywords.has(word)) {
          push("keyword", word);
        } else if (spec.booleans.has(word)) {
          push("boolean", word);
        } else if (
          spec.types.has(word) ||
          (/^[A-Z][A-Za-z0-9_]*$/.test(word) && !spec.isJson)
        ) {
          push("type", word);
        } else if (after === "(") {
          push("function", word);
        } else {
          push("plain", word);
        }
        i += word.length;
        continue;
      }
    }

    // Operators & punctuation
    if (/[=+\-*/<>!&|?:;,.{}()[\]]/.test(ch)) {
      push("operator", ch);
      i++;
      continue;
    }

    push("plain", ch);
    i++;
  }

  return tokens;
}

/**
 * Splits a token stream into per-line token arrays so callers can render line numbers.
 */
export function splitTokensByLine(tokens: Token[]): Token[][] {
  const lines: Token[][] = [[]];

  for (const token of tokens) {
    const parts = token.value.split("\n");
    for (let p = 0; p < parts.length; p++) {
      if (p > 0) {
        lines.push([]);
      }
      if (parts[p].length > 0) {
        lines[lines.length - 1].push({ type: token.type, value: parts[p] });
      }
    }
  }

  return lines;
}

interface CodeHighlighterProps {
  code: string;
  language: string;
  showLineNumbers?: boolean;
}

export function CodeHighlighter({
  code,
  language,
  showLineNumbers = false,
}: CodeHighlighterProps) {
  const tokens = tokenizeCode(code, language);

  if (!showLineNumbers) {
    return (
      <>
        {tokens.map((tok, idx) => (
          <span key={idx} className={TOKEN_CLASSES[tok.type]}>
            {tok.value}
          </span>
        ))}
      </>
    );
  }

  const lines = splitTokensByLine(tokens);

  return (
    <table className="w-full border-collapse font-mono text-xs">
      <tbody>
        {lines.map((lineTokens, lineIdx) => (
          <tr key={lineIdx} className="hover:bg-zinc-900/40">
            <td className="w-10 select-none pr-3 text-right align-top text-[11px] text-zinc-600">
              {lineIdx + 1}
            </td>
            <td className="whitespace-pre-wrap break-all">
              {lineTokens.length === 0 ? (
                <Fragment>{" "}</Fragment>
              ) : (
                lineTokens.map((tok, tIdx) => (
                  <span key={tIdx} className={TOKEN_CLASSES[tok.type]}>
                    {tok.value}
                  </span>
                ))
              )}
            </td>
          </tr>
        ))}
      </tbody>
    </table>
  );
}
