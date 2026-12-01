import { Fragment, ReactNode } from "react";
import { CodeHighlighter } from "./CodeHighlighter";

interface MarkdownRendererProps {
  content: string;
}

/**
 * Renders inline markdown formatting (code, bold, italic, strikethrough, links)
 * into safe React nodes without dangerouslySetInnerHTML.
 */
function renderInline(text: string): ReactNode[] {
  const nodes: ReactNode[] = [];
  const tokenRegex =
    /(`[^`]+`|\*\*[^*]+\*\*|__[^_]+__|~~[^~]+~~|\*[^*]+\*|_[^_]+_|\[([^\]]+)\]\(([^)]+)\))/g;

  let lastIndex = 0;
  let match: RegExpExecArray | null;
  let key = 0;

  while ((match = tokenRegex.exec(text)) !== null) {
    if (match.index > lastIndex) {
      nodes.push(text.slice(lastIndex, match.index));
    }

    const token = match[0];
    if (token.startsWith("`") && token.endsWith("`")) {
      nodes.push(
        <code
          key={key++}
          className="rounded border border-[#27272a] bg-zinc-900 px-1.5 py-0.5 font-mono text-[11px] text-indigo-300"
        >
          {token.slice(1, -1)}
        </code>
      );
    } else if (
      (token.startsWith("**") && token.endsWith("**")) ||
      (token.startsWith("__") && token.endsWith("__"))
    ) {
      nodes.push(
        <strong key={key++} className="font-semibold text-zinc-100">
          {renderInline(token.slice(2, -2))}
        </strong>
      );
    } else if (token.startsWith("~~") && token.endsWith("~~")) {
      nodes.push(
        <del key={key++} className="text-zinc-500 line-through">
          {renderInline(token.slice(2, -2))}
        </del>
      );
    } else if (
      (token.startsWith("*") && token.endsWith("*")) ||
      (token.startsWith("_") && token.endsWith("_"))
    ) {
      nodes.push(
        <em key={key++} className="italic text-zinc-200">
          {renderInline(token.slice(1, -1))}
        </em>
      );
    } else if (match[2] !== undefined && match[3] !== undefined) {
      const label = match[2];
      const href = match[3];
      const isSafe =
        href.startsWith("http://") ||
        href.startsWith("https://") ||
        href.startsWith("#") ||
        href.startsWith("/");
      nodes.push(
        isSafe ? (
          <a
            key={key++}
            href={href}
            target="_blank"
            rel="noreferrer"
            className="text-indigo-400 underline decoration-indigo-500/40 underline-offset-2 hover:text-indigo-300"
          >
            {label}
          </a>
        ) : (
          <span key={key++} className="text-indigo-400">
            {label}
          </span>
        )
      );
    }

    lastIndex = match.index + token.length;
  }

  if (lastIndex < text.length) {
    nodes.push(text.slice(lastIndex));
  }

  return nodes;
}

function isTableSeparator(line: string): boolean {
  return /^\s*\|?(\s*:?-+:?\s*\|)+\s*:?-+:?\s*\|?\s*$/.test(line);
}

function parseTableRow(line: string): string[] {
  return line
    .trim()
    .replace(/^\|/, "")
    .replace(/\|$/, "")
    .split("|")
    .map((cell) => cell.trim());
}

/**
 * Lightweight, zero-dependency Markdown renderer styled for Vex's dark DevTools UI.
 */
export function MarkdownRenderer({ content }: MarkdownRendererProps) {
  const lines = content.replace(/\r\n/g, "\n").split("\n");
  const blocks: ReactNode[] = [];
  let i = 0;
  let key = 0;

  while (i < lines.length) {
    const line = lines[i];

    // Blank line
    if (!line.trim()) {
      i++;
      continue;
    }

    // Fenced code block (```lang)
    const fenceMatch = line.match(/^```(\S*)\s*$/);
    if (fenceMatch) {
      const lang = fenceMatch[1] || "text";
      const codeLines: string[] = [];
      i++;
      while (i < lines.length && !lines[i].startsWith("```")) {
        codeLines.push(lines[i]);
        i++;
      }
      i++; // skip closing ```
      blocks.push(
        <div
          key={key++}
          className="my-3 overflow-hidden rounded-md border border-[#27272a] bg-zinc-950"
        >
          <div className="flex items-center justify-between border-b border-[#27272a] bg-zinc-900/60 px-3 py-1 text-[10px] font-mono uppercase tracking-wider text-zinc-500">
            <span>{lang}</span>
          </div>
          <pre className="overflow-x-auto p-3 font-mono text-xs leading-5 text-zinc-200">
            <code>
              <CodeHighlighter code={codeLines.join("\n")} language={lang} />
            </code>
          </pre>
        </div>
      );
      continue;
    }

    // Horizontal rule
    if (/^\s*(---|\*\*\*|___)\s*$/.test(line)) {
      blocks.push(<hr key={key++} className="my-4 border-[#27272a]" />);
      i++;
      continue;
    }

    // Heading (# to ######)
    const headingMatch = line.match(/^(#{1,6})\s+(.+)$/);
    if (headingMatch) {
      const level = headingMatch[1].length;
      const text = headingMatch[2];
      const headingClasses: Record<number, string> = {
        1: "mt-5 mb-3 border-b border-[#27272a] pb-2 text-lg font-bold text-zinc-100",
        2: "mt-4 mb-2 border-b border-[#27272a]/70 pb-1.5 text-base font-semibold text-zinc-100",
        3: "mt-3.5 mb-1.5 text-sm font-semibold text-zinc-200",
        4: "mt-3 mb-1 text-xs font-semibold uppercase tracking-wide text-zinc-300",
        5: "mt-2.5 mb-1 text-xs font-medium text-zinc-400",
        6: "mt-2 mb-1 text-xs font-medium text-zinc-500",
      };
      blocks.push(
        <div key={key++} className={headingClasses[level]}>
          {renderInline(text)}
        </div>
      );
      i++;
      continue;
    }

    // Blockquote
    if (line.trimStart().startsWith(">")) {
      const quoteLines: string[] = [];
      while (i < lines.length && lines[i].trimStart().startsWith(">")) {
        quoteLines.push(lines[i].replace(/^\s*>\s?/, ""));
        i++;
      }
      blocks.push(
        <blockquote
          key={key++}
          className="my-3 border-l-2 border-indigo-500/60 bg-indigo-500/5 py-1.5 pr-3 pl-3 text-xs leading-relaxed text-zinc-300"
        >
          {quoteLines.map((ql, idx) => (
            <p key={idx} className={idx > 0 ? "mt-1" : ""}>
              {renderInline(ql)}
            </p>
          ))}
        </blockquote>
      );
      continue;
    }

    // GFM Table
    if (
      line.includes("|") &&
      i + 1 < lines.length &&
      isTableSeparator(lines[i + 1])
    ) {
      const headers = parseTableRow(line);
      i += 2; // skip header & separator
      const rows: string[][] = [];
      while (i < lines.length && lines[i].includes("|") && lines[i].trim()) {
        rows.push(parseTableRow(lines[i]));
        i++;
      }
      blocks.push(
        <div
          key={key++}
          className="my-3 overflow-x-auto rounded-md border border-[#27272a]"
        >
          <table className="w-full border-collapse text-left text-xs">
            <thead className="bg-zinc-900/80 text-zinc-200">
              <tr>
                {headers.map((h, idx) => (
                  <th
                    key={idx}
                    className="border-b border-[#27272a] px-3 py-2 font-semibold"
                  >
                    {renderInline(h)}
                  </th>
                ))}
              </tr>
            </thead>
            <tbody className="divide-y divide-[#27272a]/60">
              {rows.map((row, rIdx) => (
                <tr key={rIdx} className="hover:bg-zinc-900/30">
                  {headers.map((_, cIdx) => (
                    <td key={cIdx} className="px-3 py-1.5 text-zinc-300">
                      {renderInline(row[cIdx] ?? "")}
                    </td>
                  ))}
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      );
      continue;
    }

    // Unordered or task list
    if (/^\s*[-*+]\s+/.test(line)) {
      const items: { checked?: boolean; text: string }[] = [];
      while (i < lines.length && /^\s*[-*+]\s+/.test(lines[i])) {
        const raw = lines[i].replace(/^\s*[-*+]\s+/, "");
        const taskMatch = raw.match(/^\[( |x|X)\]\s+(.*)$/);
        if (taskMatch) {
          items.push({
            checked: taskMatch[1].toLowerCase() === "x",
            text: taskMatch[2],
          });
        } else {
          items.push({ text: raw });
        }
        i++;
      }
      blocks.push(
        <ul key={key++} className="my-2 space-y-1 pl-4 text-xs text-zinc-300">
          {items.map((item, idx) => (
            <li key={idx} className="flex items-start gap-2 leading-relaxed">
              {item.checked !== undefined ? (
                <input
                  type="checkbox"
                  checked={item.checked}
                  readOnly
                  className="mt-1 h-3 w-3 rounded border-[#27272a] bg-zinc-900 accent-indigo-500"
                />
              ) : (
                <span className="mt-1.5 h-1.5 w-1.5 shrink-0 rounded-full bg-indigo-400/70" />
              )}
              <span>{renderInline(item.text)}</span>
            </li>
          ))}
        </ul>
      );
      continue;
    }

    // Ordered list
    if (/^\s*\d+\.\s+/.test(line)) {
      const items: string[] = [];
      while (i < lines.length && /^\s*\d+\.\s+/.test(lines[i])) {
        items.push(lines[i].replace(/^\s*\d+\.\s+/, ""));
        i++;
      }
      blocks.push(
        <ol
          key={key++}
          className="my-2 list-decimal space-y-1 pl-5 text-xs leading-relaxed text-zinc-300"
        >
          {items.map((item, idx) => (
            <li key={idx}>{renderInline(item)}</li>
          ))}
        </ol>
      );
      continue;
    }

    // Paragraph (consume consecutive plain lines)
    const paraLines: string[] = [];
    while (
      i < lines.length &&
      lines[i].trim() &&
      !lines[i].startsWith("```") &&
      !/^(#{1,6})\s+/.test(lines[i]) &&
      !lines[i].trimStart().startsWith(">") &&
      !/^\s*[-*+]\s+/.test(lines[i]) &&
      !/^\s*\d+\.\s+/.test(lines[i]) &&
      !/^\s*(---|\*\*\*|___)\s*$/.test(lines[i])
    ) {
      paraLines.push(lines[i]);
      i++;
    }

    blocks.push(
      <p key={key++} className="my-2 text-xs leading-relaxed text-zinc-300">
        {paraLines.map((pl, idx) => (
          <Fragment key={idx}>
            {idx > 0 && " "}
            {renderInline(pl)}
          </Fragment>
        ))}
      </p>
    );
  }

  return <div className="space-y-0.5">{blocks}</div>;
}
