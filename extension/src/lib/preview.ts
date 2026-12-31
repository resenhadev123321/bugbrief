/**
 * Lightweight, XSS-safe Markdown -> HTML preview renderer for the extension review page.
 * Escapes all HTML entities before applying safe structural formatting.
 */

export function escapeHtml(raw: string): string {
  return raw
    .replace(/&/g, "&amp;")
    .replace(/</g, "&lt;")
    .replace(/>/g, "&gt;")
    .replace(/"/g, "&quot;")
    .replace(/'/g, "&#39;");
}

function formatInline(escaped: string): string {
  return escaped
    .replace(/`([^`]+)`/g, "<code>$1</code>")
    .replace(/\*\*([^*]+)\*\*/g, "<strong>$1</strong>")
    .replace(/_([^_]+)_/g, "<em>$1</em>");
}

export function renderSafeMarkdownPreview(markdown: string): string {
  const lines = markdown.split("\n");
  const html: string[] = [];
  let inCode = false;
  let inTable = false;
  let inOl = false;
  let inUl = false;

  const closeLists = () => {
    if (inOl) {
      html.push("</ol>");
      inOl = false;
    }
    if (inUl) {
      html.push("</ul>");
      inUl = false;
    }
    if (inTable) {
      html.push("</tbody></table>");
      inTable = false;
    }
  };

  for (const rawLine of lines) {
    if (rawLine.startsWith("```")) {
      closeLists();
      if (!inCode) {
        html.push("<pre><code>");
        inCode = true;
      } else {
        html.push("</code></pre>");
        inCode = false;
      }
      continue;
    }

    if (inCode) {
      html.push(escapeHtml(rawLine) + "\n");
      continue;
    }

    const trimmed = rawLine.trim();
    if (!trimmed) {
      closeLists();
      continue;
    }

    if (trimmed === "---") {
      closeLists();
      html.push("<hr />");
      continue;
    }

    if (trimmed.startsWith("# ")) {
      closeLists();
      html.push(`<h1>${formatInline(escapeHtml(trimmed.slice(2)))}</h1>`);
      continue;
    }

    if (trimmed.startsWith("## ")) {
      closeLists();
      html.push(`<h2>${formatInline(escapeHtml(trimmed.slice(3)))}</h2>`);
      continue;
    }

    if (trimmed.startsWith("|") && trimmed.endsWith("|")) {
      const cells = trimmed
        .slice(1, -1)
        .split("|")
        .map((c) => c.trim());
      if (cells.every((c) => /^:?-{3,}:?$/.test(c))) {
        continue;
      }
      if (!inTable) {
        closeLists();
        html.push("<table><thead><tr>");
        for (const c of cells) {
          html.push(`<th>${formatInline(escapeHtml(c))}</th>`);
        }
        html.push("</tr></thead><tbody>");
        inTable = true;
      } else {
        html.push("<tr>");
        for (const c of cells) {
          html.push(`<td>${formatInline(escapeHtml(c))}</td>`);
        }
        html.push("</tr>");
      }
      continue;
    }

    const olMatch = trimmed.match(/^\d+\.\s+(.*)$/);
    if (olMatch) {
      if (inUl) {
        html.push("</ul>");
        inUl = false;
      }
      if (inTable) {
        html.push("</tbody></table>");
        inTable = false;
      }
      if (!inOl) {
        html.push("<ol>");
        inOl = true;
      }
      html.push(`<li>${formatInline(escapeHtml(olMatch[1]))}</li>`);
      continue;
    }

    if (trimmed.startsWith("- ")) {
      if (inOl) {
        html.push("</ol>");
        inOl = false;
      }
      if (inTable) {
        html.push("</tbody></table>");
        inTable = false;
      }
      if (!inUl) {
        html.push("<ul>");
        inUl = true;
      }
      html.push(`<li>${formatInline(escapeHtml(trimmed.slice(2)))}</li>`);
      continue;
    }

    closeLists();
    html.push(`<p>${formatInline(escapeHtml(trimmed))}</p>`);
  }

  if (inCode) html.push("</code></pre>");
  closeLists();
  return html.join("\n");
}
