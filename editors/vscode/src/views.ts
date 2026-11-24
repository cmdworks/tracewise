import * as vscode from "vscode";
import type { Row } from "./timeline.ts";

// The sidebar views: thin tree providers over rows that were already worked out (see timeline.ts).

const ICON: Record<Row["kind"], vscode.ThemeIcon> = {
  agent: new vscode.ThemeIcon("hubot", new vscode.ThemeColor("charts.orange")),
  human: new vscode.ThemeIcon("account", new vscode.ThemeColor("charts.blue")),
  other: new vscode.ThemeIcon("circle-outline"),
};

export interface Loaded<T> {
  rows: T[];
  /** Shown instead of the list when there is nothing to list, or why. */
  message?: string;
}

abstract class Provider<T> implements vscode.TreeDataProvider<T> {
  private readonly emitter = new vscode.EventEmitter<void>();
  readonly onDidChangeTreeData = this.emitter.event;
  view: vscode.TreeView<T> | undefined;
  protected rows: T[] = [];
  private readonly load: () => Promise<Loaded<T>>;

  constructor(load: () => Promise<Loaded<T>>) {
    this.load = load;
  }

  async refresh(): Promise<void> {
    const loaded = await this.load();
    this.rows = loaded.rows;
    if (this.view) this.view.message = loaded.message;
    this.emitter.fire();
  }

  abstract getTreeItem(element: T): vscode.TreeItem;

  getChildren(): T[] {
    return this.rows;
  }
}

/** The timeline and the "needs a reason" list: one row per change; a click shows the change. */
export class ChangesProvider extends Provider<Row> {
  private readonly context: string;

  constructor(context: "change" | "pending", load: () => Promise<Loaded<Row>>) {
    super(load);
    this.context = context;
  }

  getTreeItem(row: Row): vscode.TreeItem {
    const item = new vscode.TreeItem(row.label, vscode.TreeItemCollapsibleState.None);
    item.description = row.description;
    item.tooltip = row.tooltip;
    item.iconPath = ICON[row.kind];
    item.contextValue = row.marker ? "marker" : this.context;
    item.command = { command: "tracewise.showChangeById", title: "Show the change", arguments: [row.id] };
    return item;
  }
}

export interface StatusRow {
  label: string;
  description: string;
}

export class StatusProvider extends Provider<StatusRow> {
  getTreeItem(row: StatusRow): vscode.TreeItem {
    const item = new vscode.TreeItem(row.label, vscode.TreeItemCollapsibleState.None);
    item.description = row.description;
    return item;
  }
}
