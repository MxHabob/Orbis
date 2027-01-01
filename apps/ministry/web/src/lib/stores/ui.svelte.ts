class UiStore {
  focusMode = $state(false);
  showDownloadsPopover = $state(false);

  toggleFocusMode() {
    this.focusMode = !this.focusMode;
  }

  setFocusMode(value: boolean) {
    this.focusMode = value;
  }
}

export const uiStore = new UiStore();
