export interface StorageAdapter {
  getItem(key: string): string | null;
  setItem(key: string, value: string): void;
  removeItem(key: string): void;
}

class BrowserStorageAdapter implements StorageAdapter {
  constructor(private readonly kind: "local" | "session") {}

  private resolve(): Storage | null {
    if (typeof window === "undefined") return null;
    try {
      return this.kind === "local"
        ? window.localStorage
        : window.sessionStorage;
    } catch {
      return null;
    }
  }

  getItem(key: string): string | null {
    const storage = this.resolve();
    if (!storage) return null;
    try {
      return storage.getItem(key);
    } catch {
      return null;
    }
  }

  setItem(key: string, value: string): void {
    const storage = this.resolve();
    if (!storage) return;
    try {
      storage.setItem(key, value);
    } catch {
      // Ignore storage quota or private-mode write errors
    }
  }

  removeItem(key: string): void {
    const storage = this.resolve();
    if (!storage) return;
    try {
      storage.removeItem(key);
    } catch {
      // Ignore removal errors
    }
  }
}

export class MemoryStorageAdapter implements StorageAdapter {
  private readonly store = new Map<string, string>();

  getItem(key: string): string | null {
    return this.store.get(key) ?? null;
  }

  setItem(key: string, value: string): void {
    this.store.set(key, value);
  }

  removeItem(key: string): void {
    this.store.delete(key);
  }

  clear(): void {
    this.store.clear();
  }
}

export const localStorageAdapter: StorageAdapter = new BrowserStorageAdapter(
  "local",
);
export const sessionStorageAdapter: StorageAdapter = new BrowserStorageAdapter(
  "session",
);
