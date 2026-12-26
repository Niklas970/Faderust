import { action, type KeyDownEvent, SingletonAction } from "@elgato/streamdeck";

import { faderust } from "../connection";

/** Pauses or resumes what plays on the paired sender computers (the network input's play/pause key). */
@action({ UUID: "com.niklas970.faderust.media" })
export class Media extends SingletonAction {
  override async onKeyDown(ev: KeyDownEvent): Promise<void> {
    if (!faderust.connected) return ev.action.showAlert();
    faderust.send({ type: "mediaToggle" });
    await ev.action.showOk();
  }
}
