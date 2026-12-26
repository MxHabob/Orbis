import { isDesktopApp } from "#lib/api/runtime";
import { uiStore } from "#lib/stores";

export function createLiveWindow() {
  let compact = $state(false);
  let busy = $state(false);
  let reset: (() => Promise<void>) | undefined;
  let transition: Promise<void> | undefined;
  let closing = false;

  async function enter(stage?: HTMLElement) {
    if (!isDesktopApp) {
      const video =
        stage?.querySelector<HTMLVideoElement>("video[data-remote=true]") ??
        stage?.querySelector("video");
      if (!video || !document.pictureInPictureEnabled)
        throw new Error("Video unavailable");
      await video.requestPictureInPicture();
      compact = true;
      const onExit = () => {
        compact = false;
        reset = undefined;
      };
      video.addEventListener("leavepictureinpicture", onExit, { once: true });
      reset = async () => {
        if (document.pictureInPictureElement === video)
          await document.exitPictureInPicture();
        video.removeEventListener("leavepictureinpicture", onExit);
      };
      return;
    }

    const [{ getCurrentWindow }, { pinClassroom }] = await Promise.all([
      import("@tauri-apps/api/window"),
      import("./desktop-classroom"),
    ]);
    const focus = uiStore.focusMode;
    const restoreDesktop = await pinClassroom(getCurrentWindow());
    reset = async () => {
      uiStore.focusMode = focus;
      await restoreDesktop();
    };
    uiStore.focusMode = true;
    compact = true;
  }

  async function restore() {
    if (!reset) return;
    await reset();
    reset = undefined;
    compact = false;
  }

  async function toggle(stage?: HTMLElement) {
    if (busy || closing) return;
    busy = true;
    try {
      transition = compact ? restore() : enter(stage);
      await transition;
    } finally {
      transition = undefined;
      busy = false;
    }
  }

  return {
    get compact() {
      return compact;
    },
    get busy() {
      return busy;
    },
    toggle,
    async restore() {
      closing = true;
      try {
        await transition;
      } finally {
        await restore();
      }
    },
  };
}
