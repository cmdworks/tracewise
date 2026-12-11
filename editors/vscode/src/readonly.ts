/**
 * Read-only pages (a change's diff, a line's history) shown as documents of the `tracewise:` scheme. An untitled document would
 * do as well to look at, but VS Code asks to save it when it is closed; a document from a content provider is never saved.
 */
export const SCHEME = "tracewise";

/** The path of a page: its title in the tab is the last part, and the extension picks the language (`.diff`, `.json`). */
export function pagePath(title: string, kind: "diff" | "json"): string {
  // a slash would split the title into folders; the tab shows only the last one
  return `/${title.replace(/[\\/]/g, "∕")}.${kind}`;
}

/** The text of each page by its path, kept while the extension runs (the pages are small; the newest few hundred are plenty). */
export class Pages {
  private readonly texts = new Map<string, string>();
  private readonly limit: number;

  constructor(limit = 200) {
    this.limit = limit;
  }

  put(path: string, text: string): void {
    this.texts.delete(path);
    this.texts.set(path, text);
    while (this.texts.size > this.limit) {
      const oldest = this.texts.keys().next().value as string;
      this.texts.delete(oldest);
    }
  }

  get(path: string): string {
    return this.texts.get(path) ?? "(this page is gone: open it again from Tracewise)";
  }
}
