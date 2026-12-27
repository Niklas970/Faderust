/**
 * Connection to the Faderust app: a WebSocket on 127.0.0.1 (see
 * crates/core/src/remote.rs). Reconnects on its own while Faderust is closed.
 */
import { EventEmitter } from "node:events";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import WebSocket from "ws";

export const PORT = 47811;
const RETRY_MS = 2000;

/**
 * The secret Faderust writes to its config folder, which only programs of
 * this Windows user can read. `FADERUST_TOKEN_FILE` is for tests.
 */
export function readToken(): string {
  const appdata = process.env.APPDATA ?? "";
  // Faderust moved its folder from the old app id to "Faderust" (0.8).
  const files = process.env.FADERUST_TOKEN_FILE
    ? [process.env.FADERUST_TOKEN_FILE]
    : [
        join(appdata, "Faderust", "remote.token"),
        join(appdata, "io.github.niklas970.faderust", "remote.token"),
      ];
  for (const file of files) {
    try {
      const token = readFileSync(file, "utf8").trim();
      if (token) return token;
    } catch {
      // try the next place
    }
  }
  return "";
}

export type Gain = { db: number; muted: boolean };

export type State = {
  protocol: number;
  inputs: string[];
  /** The program (e.g. `spotify.exe`) behind each input, `null` for devices (protocol 4). */
  inputApps?: (string | null)[];
  outputs: string[];
  /** `gains[input][output]`. */
  gains: Gain[][];
  /** Mute of each whole input (protocol 2). */
  inputMuted: boolean[];
  /** Master fader of each output (protocol 2). */
  masters: Gain[];
  presets: string[];
  activePreset: string | null;
  /** An output is being recorded. */
  recording?: boolean;
};

export type Endpoint = {
  id: string;
  name: string;
  isDefault: boolean;
  isDefaultCommunications: boolean;
  volume: number;
  muted: boolean;
};

export type Devices = {
  supported: boolean;
  playback: Endpoint[];
  recording: Endpoint[];
};

export type Request =
  | { type: "setGain"; input: number; output: number; db: number }
  | { type: "addGain"; input: number; output: number; delta: number }
  | { type: "setMuted"; input: number; output: number; muted: boolean }
  | { type: "toggleMuted"; input: number; output: number }
  | { type: "addStripGain"; input: number; delta: number }
  | { type: "setInputMuted"; input: number; muted: boolean }
  | { type: "setMasterGain"; output: number; db: number }
  | { type: "addMasterGain"; output: number; delta: number }
  | { type: "setMasterMuted"; output: number; muted: boolean }
  | { type: "loadPreset"; name: string }
  | { type: "mediaToggle" }
  | { type: "recordToggle" }
  | { type: "setDefaultDevice"; id: string; communications: boolean };

type Push =
  | ({ type: "state" } & State)
  | { type: "icons"; icons: Record<string, string> }
  | ({ type: "devices" } & Devices)
  | { type: "error"; message: string };

export class Faderust extends EventEmitter<{ change: []; error: [string] }> {
  state: State | null = null;
  devices: Devices | null = null;
  /** Program icons as base64 PNG by executable name (protocol 4). */
  icons: Record<string, string> = {};
  #ws: WebSocket | null = null;
  #timer: NodeJS.Timeout | null = null;
  readonly url: string;
  /** Plugin version, told to Faderust on connecting so the app can offer updates. */
  version: string | null = null;

  constructor(url = `ws://127.0.0.1:${PORT}`) {
    super();
    this.url = url;
  }

  get connected(): boolean {
    return this.#ws?.readyState === WebSocket.OPEN && this.state !== null;
  }

  /** The icon (base64 PNG) of the program a strip plays, if it is one and Faderust sent it. */
  iconOf(input: number): string | undefined {
    const exe = this.state?.inputApps?.[input];
    return exe ? this.icons[exe] : undefined;
  }

  connect(): void {
    const ws = new WebSocket(this.url);
    this.#ws = ws;
    ws.on("open", () => {
      // Faderust takes nothing from a client that has not said hello first.
      ws.send(JSON.stringify({ type: "hello", plugin: this.version ?? "", token: readToken() }));
    });
    ws.on("message", (data) => this.#receive(data.toString()));
    ws.on("close", () => {
      if (this.#ws !== ws) return;
      this.#ws = null;
      const had = this.state !== null;
      this.state = null;
      this.devices = null;
      this.icons = {};
      if (had) this.emit("change");
      this.#timer = setTimeout(() => this.connect(), RETRY_MS);
    });
    // "close" follows and schedules the retry.
    ws.on("error", () => {});
  }

  close(): void {
    if (this.#timer) clearTimeout(this.#timer);
    const ws = this.#ws;
    this.#ws = null;
    ws?.close();
  }

  /** False when Faderust is not running. */
  send(req: Request): boolean {
    if (!this.connected) return false;
    this.#ws!.send(JSON.stringify(req));
    return true;
  }

  #receive(text: string): void {
    let msg: Push;
    try {
      msg = JSON.parse(text);
    } catch {
      return;
    }
    switch (msg.type) {
      case "state": {
        const { type: _, ...state } = msg;
        this.state = state;
        this.emit("change");
        break;
      }
      case "icons":
        this.icons = msg.icons;
        this.emit("change");
        break;
      case "devices": {
        const { type: _, ...devices } = msg;
        this.devices = devices;
        this.emit("change");
        break;
      }
      case "error":
        this.emit("error", msg.message);
        break;
    }
  }
}

/** Fader text like the app shows it. */
export function formatDb(gain: Gain | undefined): string {
  if (!gain) return "–";
  if (gain.muted) return "Stumm";
  if (gain.db <= -60) return "−∞";
  const db = Math.round(gain.db * 2) / 2;
  return `${db > 0 ? "+" : db < 0 ? "−" : ""}${Math.abs(db).toFixed(1)} dB`;
}

/** Fader travel 0…100 with the app's taper (crates/gui/src/scale.rs). */
export function faderPercent(db: number): number {
  let p: number;
  if (db <= -60) p = 0;
  else if (db < -24) p = 0.05 + ((db + 60) / 36) * 0.2;
  else p = 0.25 + ((Math.min(db, 24) + 24) / 48) * 0.75;
  return Math.round(p * 100);
}

/** What a desk strip's fader shows: the loudest output it plays on. */
export function stripGain(row: Gain[] | undefined): Gain | undefined {
  if (!row?.length) return undefined;
  const on = row.filter((g) => !g.muted);
  const db = (on.length ? on : row).reduce((m, g) => Math.max(m, g.db), -120);
  return { db, muted: on.length === 0 };
}
