import { api } from "$lib/api/client";
import { saveExportedFile } from "$lib/shared/utils/download";
import { serializeDocument, type TemplateDocument } from "@docforge/core";

export function getSafeTemplateFileName(
  title: string | undefined,
  ext: string,
): string {
  const base =
    (title || "template").replace(/[\\/:*?"<>|]+/g, "-").trim() || "template";
  return `${base}.${ext}`;
}

export function stripVarText(val: unknown): string {
  if (typeof val !== "string") return "";
  return val
    .replace(/\{\{[^}]*\}\}/g, "")
    .replace(/\s{2,}/g, " ")
    .trim();
}

export function buildPlainDocumentWithoutVariables(
  sourceDoc: TemplateDocument,
): TemplateDocument {
  const cloned = JSON.parse(JSON.stringify(sourceDoc)) as TemplateDocument;
  const walk = (node: any) => {
    if (!node || typeof node !== "object") return;
    if (node.props) {
      if (typeof node.props.content === "string") {
        node.props.content = stripVarText(node.props.content);
      }
      if (typeof node.props.text === "string") {
        node.props.text = stripVarText(node.props.text);
      }
      if (typeof node.props.value === "string") {
        node.props.value = stripVarText(node.props.value);
      }
      if (typeof node.props.srcExpression === "string") {
        node.props.srcExpression = "";
      }
      if (node.type === "Table") {
        node.props.dataSource = undefined;
        if (Array.isArray(node.props.columns)) {
          node.props.columns = node.props.columns.map((col: any) => ({
            ...col,
            header: stripVarText(col.header),
            field: "",
            formula: undefined,
            summaryFormula: undefined,
          }));
        }
        if (Array.isArray(node.props.rows)) {
          node.props.rows = node.props.rows.map((row: any) => ({
            ...row,
            cells: Array.isArray(row.cells)
              ? row.cells.map((cell: any) => ({
                  ...cell,
                  content: stripVarText(cell.content),
                }))
              : row.cells,
          }));
        }
      }
    }
    if (Array.isArray(node.children)) {
      for (const child of node.children) walk(child);
    }
  };
  for (const page of cloned.pages ?? []) walk(page);
  return cloned;
}

async function toDataUrl(url: string): Promise<string | null> {
  if (!url || url.startsWith("data:")) return url || null;
  try {
    const res = await fetch(url);
    if (!res.ok) return null;
    const blob = await res.blob();
    return await new Promise<string | null>((resolve) => {
      const reader = new FileReader();
      reader.onloadend = () =>
        resolve(typeof reader.result === "string" ? reader.result : null);
      reader.onerror = () => resolve(null);
      reader.readAsDataURL(blob);
    });
  } catch {
    return null;
  }
}

export async function cloneActivePageSvg(): Promise<{
  svg: SVGSVGElement;
  w: number;
  h: number;
} | null> {
  const rawSvg = (document.querySelector(
    ".page-paper-active > svg:not(.page-overlay-layer)",
  ) ||
    document.querySelector(
      ".page-paper > svg:not(.page-overlay-layer)",
    )) as SVGSVGElement | null;
  if (!rawSvg) return null;

  const clone = rawSvg.cloneNode(true) as SVGSVGElement;
  const vb = rawSvg.viewBox.baseVal;
  const w = vb && vb.width > 0 ? vb.width : rawSvg.clientWidth || 794;
  const h = vb && vb.height > 0 ? vb.height : rawSvg.clientHeight || 1123;
  clone.setAttribute("xmlns", "http://www.w3.org/2000/svg");
  clone.setAttribute("xmlns:xlink", "http://www.w3.org/1999/xlink");
  clone.setAttribute("width", String(w));
  clone.setAttribute("height", String(h));
  const bg = clone.querySelector(".page-bg");
  if (bg) bg.setAttribute("fill", "#ffffff");

  // Convert <foreignObject> HTML text into native SVG <text> for standalone SVG & Canvas compatibility
  const liveFOs = Array.from(rawSvg.querySelectorAll("foreignObject"));
  const cloneFOs = Array.from(clone.querySelectorAll("foreignObject"));
  const svgNS = "http://www.w3.org/2000/svg";

  for (let i = 0; i < cloneFOs.length; i++) {
    const cfo = cloneFOs[i]!;
    const lfo = liveFOs[i];
    const inner = (lfo?.firstElementChild as HTMLElement | null) ?? null;
    const cs = inner ? getComputedStyle(inner) : null;

    const rawText = (cfo.textContent ?? "")
      .replace(/\{\{[^}]*\}\}/g, "")
      .replace(/[ \t]{2,}/g, " ")
      .trim();

    if (!rawText) {
      cfo.remove();
      continue;
    }

    const foX = Number(cfo.getAttribute("x")) || 0;
    const foY = Number(cfo.getAttribute("y")) || 0;
    const foW = Number(cfo.getAttribute("width")) || 100;
    const fontSize = cs ? parseFloat(cs.fontSize) || 12 : 12;
    const fontFamily = cs?.fontFamily || "IBM Plex Sans Arabic, sans-serif";
    const fontWeight = cs?.fontWeight || "400";
    const color =
      cs?.color && cs.color !== "rgba(0, 0, 0, 0)" ? cs.color : "#0f172a";
    const textAlign = cs?.textAlign || "start";
    const dir = cs?.direction || "rtl";

    let anchor = "start";
    let textX = foX + 2;
    if (textAlign === "center") {
      anchor = "middle";
      textX = foX + foW / 2;
    } else if (
      textAlign === "right" ||
      (textAlign === "start" && dir === "rtl") ||
      (textAlign === "end" && dir === "ltr")
    ) {
      anchor = dir === "rtl" ? "start" : "end";
      textX = foX + foW - 2;
    } else if (
      textAlign === "left" ||
      (textAlign === "start" && dir === "ltr") ||
      (textAlign === "end" && dir === "rtl")
    ) {
      anchor = dir === "rtl" ? "end" : "start";
      textX = foX + 2;
    }

    const lines = rawText
      .split(/\r?\n/)
      .map((l) => l.trim())
      .filter(Boolean);
    const svgText = document.createElementNS(svgNS, "text");
    svgText.setAttribute("x", String(textX));
    svgText.setAttribute("y", String(foY + fontSize));
    svgText.setAttribute("text-anchor", anchor);
    svgText.setAttribute("direction", dir);
    svgText.setAttribute("font-family", fontFamily);
    svgText.setAttribute("font-size", String(fontSize));
    svgText.setAttribute("font-weight", fontWeight);
    svgText.setAttribute("fill", color);

    lines.forEach((line, lineIdx) => {
      const tspan = document.createElementNS(svgNS, "tspan");
      tspan.setAttribute("x", String(textX));
      if (lineIdx > 0) tspan.setAttribute("dy", String(fontSize * 1.35));
      tspan.textContent = line;
      svgText.appendChild(tspan);
    });

    cfo.replaceWith(svgText);
  }

  // Strip remaining {{...}} in native SVG <text> nodes
  const walker = document.createTreeWalker(clone, NodeFilter.SHOW_TEXT);
  const textNodes: Text[] = [];
  let currentNode = walker.nextNode();
  while (currentNode) {
    textNodes.push(currentNode as Text);
    currentNode = walker.nextNode();
  }
  for (const tn of textNodes) {
    if (tn.nodeValue && /\{\{[^}]*\}\}/.test(tn.nodeValue)) {
      tn.nodeValue = tn.nodeValue.replace(/\{\{[^}]*\}\}/g, "").trim();
    }
  }

  // Inline <image> hrefs as base64 data URLs
  const images = Array.from(clone.querySelectorAll("image"));
  await Promise.all(
    images.map(async (imgEl) => {
      const href =
        imgEl.getAttribute("href") || imgEl.getAttribute("xlink:href") || "";
      const dataUrl = await toDataUrl(href);
      if (dataUrl) {
        imgEl.setAttribute("href", dataUrl);
        imgEl.setAttribute("xlink:href", dataUrl);
      } else {
        imgEl.remove();
      }
    }),
  );

  // Remove dashed placeholder rects for unresolved dynamic images
  for (const rect of Array.from(clone.querySelectorAll("rect"))) {
    if (rect.getAttribute("stroke-dasharray") === "3,2") {
      rect.remove();
    }
  }

  return { svg: clone, w, h };
}

export async function exportTemplateAsJson(
  doc: TemplateDocument,
  title?: string,
): Promise<boolean> {
  return saveExportedFile({
    data: serializeDocument(doc),
    filename: getSafeTemplateFileName(title, "orbis-template.json"),
    mimeType: "application/json;charset=utf-8",
    filterName: "JSON",
    extensions: ["json"],
  });
}

export async function exportTemplateAsSvg(title?: string): Promise<boolean> {
  const res = await cloneActivePageSvg();
  if (!res) return false;
  const xml = new XMLSerializer().serializeToString(res.svg);
  return saveExportedFile({
    data: xml,
    filename: getSafeTemplateFileName(title, "svg"),
    mimeType: "image/svg+xml;charset=utf-8",
    filterName: "SVG",
    extensions: ["svg"],
  });
}

export async function exportTemplateAsPng(title?: string): Promise<boolean> {
  const res = await cloneActivePageSvg();
  if (!res) return false;
  const xml = new XMLSerializer().serializeToString(res.svg);
  const svgBlob = new Blob([xml], { type: "image/svg+xml;charset=utf-8" });
  const url = URL.createObjectURL(svgBlob);
  try {
    const img = new Image();
    await new Promise<void>((resolve, reject) => {
      img.onload = () => resolve();
      img.onerror = () => reject(new Error("SVG render failed"));
      img.src = url;
    });
    const scale = 2;
    const canvas = document.createElement("canvas");
    canvas.width = Math.round(res.w * scale);
    canvas.height = Math.round(res.h * scale);
    const ctx = canvas.getContext("2d");
    if (!ctx) return false;
    ctx.fillStyle = "#ffffff";
    ctx.fillRect(0, 0, canvas.width, canvas.height);
    ctx.scale(scale, scale);
    ctx.drawImage(img, 0, 0, res.w, res.h);
    const pngBlob = await new Promise<Blob | null>((resolve) =>
      canvas.toBlob(resolve, "image/png"),
    );
    if (!pngBlob) return false;
    return await saveExportedFile({
      data: pngBlob,
      filename: getSafeTemplateFileName(title, "png"),
      mimeType: "image/png",
      filterName: "PNG",
      extensions: ["png"],
    });
  } finally {
    URL.revokeObjectURL(url);
  }
}

export async function exportTemplateAsPdf(
  doc: TemplateDocument,
  title: string | undefined,
  locale: string,
): Promise<"saved" | "printed" | "failed"> {
  try {
    const plainDoc = buildPlainDocumentWithoutVariables(doc);
    const pdfBytes = await api.previewTemplate(
      serializeDocument(plainDoc),
      {},
      plainDoc.meta.locale ?? locale ?? "ar",
    );
    const isPdf =
      pdfBytes.length >= 4 &&
      pdfBytes[0] === 0x25 &&
      pdfBytes[1] === 0x50 &&
      pdfBytes[2] === 0x44 &&
      pdfBytes[3] === 0x46;
    if (!isPdf) throw new Error("Invalid PDF response");
    const saved = await saveExportedFile({
      data: Uint8Array.from(pdfBytes),
      filename: getSafeTemplateFileName(title, "pdf"),
      mimeType: "application/pdf",
      filterName: "PDF",
      extensions: ["pdf"],
    });
    return saved ? "saved" : "failed";
  } catch {
    const res = await cloneActivePageSvg();
    if (!res) return "failed";
    const xml = new XMLSerializer().serializeToString(res.svg);
    const filename = getSafeTemplateFileName(title, "pdf");
    const printHtml = `<!DOCTYPE html><html><head><meta charset="utf-8"><title>${filename}</title><style>@page{margin:0}body{margin:0;display:flex;justify-content:center;align-items:flex-start;background:#fff}svg{width:100%;height:auto;display:block}</style></head><body>${xml}<script>window.onload=()=>{window.focus();window.print();}<\/script></body></html>`;
    const blobUrl = URL.createObjectURL(
      new Blob([printHtml], { type: "text/html;charset=utf-8" }),
    );
    const win = window.open(blobUrl, "_blank");
    if (!win) {
      URL.revokeObjectURL(blobUrl);
      return "failed";
    }
    setTimeout(() => URL.revokeObjectURL(blobUrl), 60000);
    return "printed";
  }
}
