import { type Action, action, type KeyDownEvent } from "@elgato/streamdeck";

import { faderust } from "../connection";
import { FaderustAction } from "./base";

/** Starts or stops recording the output chosen in Faderust's recording window; lit while recording. */
@action({ UUID: "com.niklas970.faderust.record" })
export class RecordKey extends FaderustAction<Record<string, never>> {
  protected override async draw(action: Action<Record<string, never>>): Promise<void> {
    if (!action.isKey()) return;
    const on = faderust.state?.recording === true;
    await this.show(action, on, async () => {
      await action.setTitle(on ? "Stopp" : "Aufnahme");
      await action.setState(on ? 1 : 0);
    });
  }

  override async onKeyDown(ev: KeyDownEvent<Record<string, never>>): Promise<void> {
    if (!faderust.connected) return this.offline(ev.action);
    faderust.send({ type: "recordToggle" });
  }
}
