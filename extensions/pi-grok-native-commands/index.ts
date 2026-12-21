import * as path from "node:path";
import { realpathSync } from "node:fs";
import { pathToFileURL } from "node:url";
import type { ExtensionAPI, ExtensionCommandContext } from "@earendil-works/pi-coding-agent";
import type { Component } from "@earendil-works/pi-tui";

type SessionListProgress = (loaded: number, total: number) => void;

type SessionInfo = {
	path: string;
	name?: string;
};

interface SessionSelectorConstructor {
	new (
		currentSessionsLoader: (onProgress?: SessionListProgress) => Promise<SessionInfo[]>,
		allSessionsLoader: (onProgress?: SessionListProgress) => Promise<SessionInfo[]>,
		onSelect: (sessionPath: string) => void,
		onCancel: () => void,
		onExit: () => void,
		requestRender: () => void,
		options: { showRenameHint: boolean },
		currentSessionFilePath?: string,
	): Component;
}

interface SessionManagerStatic {
	list(cwd: string, sessionDir: string | undefined, onProgress?: SessionListProgress): Promise<SessionInfo[]>;
	listAll(sessionDir?: string, onProgress?: SessionListProgress): Promise<SessionInfo[]>;
}

function hostUrl(relativePath: string): string {
	const entryDir = path.dirname(realpathSync(process.argv[1]!));
	if (
		path.basename(entryDir) === "bundle" &&
		(relativePath.startsWith("modes/interactive/components/") ||
			relativePath === "core/session-manager.js" ||
			relativePath === "core/settings-manager.js")
	) {
		return new URL("index.js", pathToFileURL(entryDir).href + "/").href;
	}
	const hostDistDir = path.basename(entryDir) === "bundle" ? path.dirname(entryDir) : entryDir;
	return new URL(relativePath, pathToFileURL(hostDistDir).href + "/").href;
}

function remoteTuiAvailable(): boolean {
	return process.env.PI_GROK_REMOTE_TUI === "1";
}

function unavailableCommand(name: string, reason: string) {
	return {
		description: `[experimental] Pi native /${name} (${reason})`,
		handler: async (_args: string, ctx: ExtensionCommandContext) => {
			ctx.ui.notify(`/${name} is not exposed by Pi RPC: ${reason}`, "warning");
		},
	};
}

export default async function piGrokNativeCommands(pi: ExtensionAPI) {
	if (process.env.PI_GROK !== "1") {
		return;
	}

	const { SessionSelectorComponent, SessionManager } = await Promise.all([
		import(hostUrl("modes/interactive/components/session-selector.js")),
		import(hostUrl("core/session-manager.js")),
	]).then(([selector, manager]) => ({
		SessionSelectorComponent: selector.SessionSelectorComponent as SessionSelectorConstructor,
		SessionManager: manager.SessionManager as SessionManagerStatic,
	}));

	// The native Pi model selector needs Pi's internal ModelRuntime, which the
	// extension context does not expose (and its constructor signature has
	// since drifted). The pager-native /model (Ctrl+L) is the supported
	// selector, including save-as-default (Ctrl+S).
	pi.registerCommand("pi-model", {
		description: "[experimental] Pi native model selector unavailable; use /model",
		handler: async (_args: string, ctx: ExtensionCommandContext) => {
			ctx.ui.notify(
				"/pi-model is unavailable: Pi extension context exposes no ModelRuntime for the native selector; use /model (Ctrl+L)",
				"warning",
			);
		},
	});

	pi.registerCommand("pi-resume", {
		description: "[experimental] Open Pi's native session selector",
		handler: async (_args: string, ctx: ExtensionCommandContext) => {
			if (!remoteTuiAvailable()) {
				ctx.ui.notify("/pi-resume requires PI_GROK_REMOTE_TUI=1", "warning");
				return;
			}

			const switchSession = ctx.switchSession.bind(ctx);
			const sessionManager = ctx.sessionManager;
			await ctx.ui.custom<void>((_tui, _theme, _keybindings, done) => {
				const currentSessionsLoader = (onProgress?: (loaded: number, total: number) => void) =>
					SessionManager.list(sessionManager.getCwd(), sessionManager.getSessionDir(), onProgress);
				const allSessionsLoader = (onProgress?: (loaded: number, total: number) => void) =>
					SessionManager.listAll(sessionManager.getSessionDir(), onProgress);
				const selector = new SessionSelectorComponent(
					currentSessionsLoader,
					allSessionsLoader,
					(sessionPath) => {
						done(undefined);
						void switchSession(sessionPath);
					},
					() => done(undefined),
					() => done(undefined),
					() => {},
					{ showRenameHint: false },
					sessionManager.getSessionFile(),
				);
				return selector;
			});
		},
	});

	pi.registerCommand("pi-reload", {
		description: "Reload Pi resources using Pi's native reload lifecycle",
		handler: async (_args: string, ctx: ExtensionCommandContext) => {
			await ctx.reload();
		},
	});

	// /login /logout → default-on pi-grok-auth; /export-html /pi-share → default-on pi-grok-export.

	pi.registerCommand("pi-import", unavailableCommand("import", "Pi RPC has no import-session operation"));
}
