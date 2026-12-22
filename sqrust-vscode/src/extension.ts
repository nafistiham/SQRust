import * as vscode from "vscode";
import * as child_process from "child_process";
import * as os from "os";

interface SqrustViolation {
  file: string;
  line: number;
  col: number;
  rule: string;
  message: string;
  severity: "error" | "warning";
}

let diagnosticCollection: vscode.DiagnosticCollection;
let outputChannel: vscode.OutputChannel;

/** Pending debounce timers keyed by file URI string. */
const debounceTimers = new Map<string, ReturnType<typeof setTimeout>>();

/** Runs in progress keyed by file URI string (or "folder:" and one). */
const activeRuns = new Map<string, { cancel(): void }>();

/** Counts runs, so that an old result never replaces a newer one. */
let runCount = 0;

/** The number of the last run for each open file, by URI string. */
const lastFileRun = new Map<string, number>();

/** Failures the user has been told about. */
const shownFailures = new Set<string>();

const DEBOUNCE_MS = 300;

const INSTALL_URL = "https://github.com/nafistiham/SQRust#install";

export function activate(context: vscode.ExtensionContext): void {
  diagnosticCollection = vscode.languages.createDiagnosticCollection("sqrust");
  outputChannel = vscode.window.createOutputChannel("SQRust");
  context.subscriptions.push(diagnosticCollection, outputChannel);

  // Lint on open.
  context.subscriptions.push(
    vscode.workspace.onDidOpenTextDocument((doc) => {
      if (isEnabled() && lintOnOpen() && isSql(doc)) {
        scheduleLint(doc);
      }
    })
  );

  // Lint on save.
  context.subscriptions.push(
    vscode.workspace.onDidSaveTextDocument((doc) => {
      if (isEnabled() && lintOnSave() && isSql(doc)) {
        scheduleLint(doc);
      }
    })
  );

  // Clear diagnostics when a document is closed.
  context.subscriptions.push(
    vscode.workspace.onDidCloseTextDocument((doc) => {
      cancelPending(doc.uri.toString());
      lastFileRun.delete(doc.uri.toString());
      diagnosticCollection.delete(doc.uri);
    })
  );

  // Manual check commands.
  context.subscriptions.push(
    vscode.commands.registerCommand("sqrust.checkFile", () => {
      const editor = vscode.window.activeTextEditor;
      if (editor && isSql(editor.document)) {
        lintDocument(editor.document);
      } else {
        vscode.window.showInformationMessage(
          "SQRust: Open a saved .sql file to check it."
        );
      }
    })
  );

  context.subscriptions.push(
    vscode.commands.registerCommand("sqrust.checkWorkspace", () => {
      lintWorkspace();
    })
  );

  // Old results may be wrong for the new settings, so start over.
  context.subscriptions.push(
    vscode.workspace.onDidChangeConfiguration((event) => {
      if (event.affectsConfiguration("sqrust")) {
        cancelAll();
        shownFailures.clear();
        diagnosticCollection.clear();
        lintOpenDocuments();
      }
    })
  );

  lintOpenDocuments();
}

function lintOpenDocuments(): void {
  if (isEnabled()) {
    vscode.workspace.textDocuments.filter(isSql).forEach(scheduleLint);
  }
}

export function deactivate(): void {
  cancelAll();
  diagnosticCollection?.dispose();
  outputChannel?.dispose();
}

// ─── Debounce ────────────────────────────────────────────────────────────────

function scheduleLint(doc: vscode.TextDocument): void {
  const key = doc.uri.toString();
  const existing = debounceTimers.get(key);
  if (existing !== undefined) {
    clearTimeout(existing);
  }
  const timer = setTimeout(() => {
    debounceTimers.delete(key);
    lintDocument(doc);
  }, DEBOUNCE_MS);
  debounceTimers.set(key, timer);
}

function cancelPending(key: string): void {
  const timer = debounceTimers.get(key);
  if (timer !== undefined) {
    clearTimeout(timer);
    debounceTimers.delete(key);
  }
  activeRuns.get(key)?.cancel();
  activeRuns.delete(key);
}

function cancelAll(): void {
  for (const key of [...debounceTimers.keys(), ...activeRuns.keys()]) {
    cancelPending(key);
  }
}

// ─── Core lint logic ─────────────────────────────────────────────────────────

async function lintDocument(doc: vscode.TextDocument): Promise<void> {
  const key = doc.uri.toString();
  cancelPending(key);
  lastFileRun.set(key, ++runCount);

  const result = await runSqrust(doc.uri.fsPath, key);
  if (result.kind === "ok") {
    diagnosticCollection.set(doc.uri, result.violations.map(toDiagnostic));
  } else if (result.kind === "failed") {
    // Keep the existing diagnostics rather than silently clearing them.
    reportFailure(result.error);
  }
}

function lintWorkspace(): void {
  const folders = vscode.workspace.workspaceFolders;
  if (!folders || folders.length === 0) {
    vscode.window.showWarningMessage("SQRust: No workspace folder open.");
    return;
  }
  vscode.window.withProgress(
    {
      location: vscode.ProgressLocation.Window,
      title: "SQRust: linting workspace…",
    },
    async () => {
      // One run per folder, since each can have its own sqrust.toml.
      for (const folder of folders) {
        await lintFolder(folder);
      }
    }
  );
}

async function lintFolder(folder: vscode.WorkspaceFolder): Promise<void> {
  const key = `folder:${folder.uri.toString()}`;
  cancelPending(key);
  const run = ++runCount;
  // A file saved since then has a result of its own, or will have one soon.
  const isNewer = (uri: vscode.Uri) =>
    (lastFileRun.get(uri.toString()) ?? 0) > run;

  const result = await runSqrust(folder.uri.fsPath, key);
  if (result.kind === "failed") {
    reportFailure(result.error);
  }
  if (result.kind !== "ok") {
    return;
  }

  // Drop what this folder showed before, so fixed files don't stay marked.
  diagnosticCollection.forEach((uri) => {
    if (vscode.workspace.getWorkspaceFolder(uri) === folder && !isNewer(uri)) {
      diagnosticCollection.delete(uri);
    }
  });
  const byFile = new Map<string, vscode.Diagnostic[]>();
  for (const violation of result.violations) {
    const diagnostics = byFile.get(violation.file) ?? [];
    diagnostics.push(toDiagnostic(violation));
    byFile.set(violation.file, diagnostics);
  }
  for (const [file, diagnostics] of byFile) {
    const uri = vscode.Uri.file(file);
    if (!isNewer(uri)) {
      diagnosticCollection.set(uri, diagnostics);
    }
  }
}

// ─── Process execution ───────────────────────────────────────────────────────

/** How a run of sqrust ended. */
type RunResult =
  | { kind: "ok"; violations: SqrustViolation[] }
  | { kind: "failed"; error: Error }
  /** Replaced by a newer run, or no longer wanted. */
  | { kind: "cancelled" };

/**
 * Run sqrust and resolve once, however the process ends. A caller that waits
 * for the result, such as the progress indicator, is never left hanging.
 */
function runSqrust(targetPath: string, key: string): Promise<RunResult> {
  return new Promise((resolve) => {
    // The home folder, not the workspace: Windows looks for the program in the
    // working directory first, so a repository could supply its own sqrust.exe.
    // sqrust finds sqrust.toml from the path it is given.
    const proc = child_process.spawn(
      getExecutablePath(),
      buildArgs(targetPath),
      { cwd: os.homedir() }
    );
    // `proc.killed` stays false for a process that has just ended by itself.
    let isCancelled = false;
    const run = {
      cancel: () => {
        isCancelled = true;
        proc.kill();
      },
    };
    activeRuns.set(key, run);

    // Decode at the end. A character can be split between two chunks.
    const stdout: Buffer[] = [];
    const stderr: Buffer[] = [];
    proc.stdout.on("data", (chunk: Buffer) => stdout.push(chunk));
    proc.stderr.on("data", (chunk: Buffer) => stderr.push(chunk));

    const finish = (result: RunResult) => {
      // A newer run may have taken this key already.
      if (activeRuns.get(key) === run) {
        activeRuns.delete(key);
      }
      resolve(isCancelled ? { kind: "cancelled" } : result);
    };

    proc.on("error", (error) => finish({ kind: "failed", error }));
    proc.on("close", (code) => {
      // There is no code if something else ended the process.
      if (isCancelled || code === null) {
        finish({ kind: "cancelled" });
        return;
      }
      const output = Buffer.concat(stdout).toString("utf8");
      const errors = Buffer.concat(stderr).toString("utf8").trim();
      if (errors) {
        outputChannel.appendLine(errors);
      }
      finish(parseOutput(output, errors, code));
    });
  });
}

/** sqrust prints a JSON array, except that old versions print nothing for none. */
function parseOutput(output: string, errors: string, code: number): RunResult {
  if (code === 0 && !output.trim()) {
    return { kind: "ok", violations: [] };
  }
  let parsed: unknown;
  try {
    parsed = JSON.parse(output);
  } catch {
    parsed = undefined;
  }
  if (!Array.isArray(parsed)) {
    const reason = errors || output.trim() || "no output";
    return {
      kind: "failed",
      error: new Error(`exit code ${code}: ${reason.slice(0, 300)}`),
    };
  }
  const violations = parsed.filter(isValidViolation);
  if (violations.length < parsed.length) {
    outputChannel.appendLine(
      `[warn] Skipped ${parsed.length - violations.length} malformed violations`
    );
  }
  return { kind: "ok", violations };
}

// ─── Conversion helpers ──────────────────────────────────────────────────────

export function toDiagnostic(v: SqrustViolation): vscode.Diagnostic {
  // sqrust reports 1-indexed lines and columns; VS Code uses 0-indexed.
  const line = Math.max(0, v.line - 1);
  const col = Math.max(0, v.col - 1);
  const range = new vscode.Range(line, col, line, col + 1);
  const severity =
    v.severity === "error"
      ? vscode.DiagnosticSeverity.Error
      : vscode.DiagnosticSeverity.Warning;
  const diag = new vscode.Diagnostic(
    range,
    `[${v.rule}] ${v.message}`,
    severity
  );
  diag.source = "sqrust";
  diag.code = v.rule;
  return diag;
}

// ─── Validation ──────────────────────────────────────────────────────────────

function isValidViolation(item: unknown): item is SqrustViolation {
  if (typeof item !== "object" || item === null) {
    return false;
  }
  const v = item as Record<string, unknown>;
  return (
    typeof v["file"] === "string" &&
    typeof v["line"] === "number" &&
    typeof v["col"] === "number" &&
    typeof v["rule"] === "string" &&
    typeof v["message"] === "string" &&
    (v["severity"] === "error" || v["severity"] === "warning")
  );
}

// ─── Config helpers ──────────────────────────────────────────────────────────

function cfg(): vscode.WorkspaceConfiguration {
  return vscode.workspace.getConfiguration("sqrust");
}

function isEnabled(): boolean {
  return cfg().get<boolean>("enabled", true);
}

function lintOnSave(): boolean {
  return cfg().get<boolean>("lintOnSave", true);
}

function lintOnOpen(): boolean {
  return cfg().get<boolean>("lintOnOpen", true);
}

function getExecutablePath(): string {
  return cfg().get<string>("executablePath", "sqrust") || "sqrust";
}

function getDialect(): string {
  return cfg().get<string>("dialect", "") ?? "";
}

export function buildArgs(targetPath: string): string[] {
  const args = ["check", "--format", "json"];
  const dialect = getDialect();
  if (dialect) {
    args.push("--dialect", dialect);
  }
  args.push(targetPath);
  return args;
}

// ─── Utility ─────────────────────────────────────────────────────────────────

export function isSql(doc: vscode.TextDocument): boolean {
  // sqrust reads the file itself, so there has to be one. An unsaved document
  // or the old side of a Git diff has none.
  return (
    doc.uri.scheme === "file" &&
    (doc.languageId === "sql" || doc.uri.fsPath.toLowerCase().endsWith(".sql"))
  );
}

function isNotFound(err: Error): boolean {
  return (err as NodeJS.ErrnoException).code === "ENOENT";
}

/**
 * Show why sqrust didn't run. The same problem usually affects every file, so
 * each message appears once until the settings change.
 */
async function reportFailure(error: Error): Promise<void> {
  outputChannel.appendLine(`[error] ${error.message}`);
  const message = isNotFound(error)
    ? `SQRust: '${getExecutablePath()}' was not found. Install it, or set sqrust.executablePath.`
    : `SQRust could not check this project: ${error.message}`;
  if (shownFailures.has(message)) {
    return;
  }
  shownFailures.add(message);

  const action = isNotFound(error) ? "How to install" : "Show output";
  const chosen = await vscode.window.showErrorMessage(message, action);
  if (chosen === "How to install") {
    vscode.env.openExternal(vscode.Uri.parse(INSTALL_URL));
  } else if (chosen === "Show output") {
    outputChannel.show();
  }
}
