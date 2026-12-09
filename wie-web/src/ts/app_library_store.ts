import type { LibraryApp } from "./backend";

export class AppLibraryStore {
  private constructor(private readonly db: IDBDatabase) {}

  public static async open(): Promise<AppLibraryStore> {
    const openDatabase = () => new Promise<AppLibraryStore>((resolve, reject) => {
      const request = indexedDB.open("wie_app_library", 2);

      request.onupgradeneeded = event => {
        if (event.oldVersion < 1) {
          request.result.createObjectStore("apps", { keyPath: "id" });
          request.result.createObjectStore("archives");
        }
        request.result.createObjectStore("additionalArchives");
      };

      request.onsuccess = () => resolve(new AppLibraryStore(request.result));
      request.onerror = () => reject(request.error);
    });
    try {
      return await openDatabase();
    } catch (error) {
      if (!(error instanceof DOMException) || error.name !== "UnknownError") throw error;
      // A fresh open can recover a transient backing-store error, which WebKit reports on iOS.
      return openDatabase();
    }
  }

  public list(): Promise<LibraryApp[]> {
    return new Promise((resolve, reject) => {
      const request = this.db.transaction("apps", "readonly").objectStore("apps").getAll();

      request.onsuccess = () => {
        const apps = request.result as LibraryApp[];
        apps.sort((left, right) => left.addedAt - right.addedAt || left.id.localeCompare(right.id));
        resolve(apps);
      };
      request.onerror = () => reject(request.error);
    });
  }

  public getApp(id: string): Promise<LibraryApp | undefined> {
    return new Promise((resolve, reject) => {
      const request = this.db.transaction("apps", "readonly").objectStore("apps").get(id);

      request.onsuccess = () => resolve(request.result as LibraryApp | undefined);
      request.onerror = () => reject(request.error);
    });
  }

  public getArchive(id: string): Promise<Uint8Array | undefined> {
    return new Promise((resolve, reject) => {
      const request = this.db.transaction("archives", "readonly").objectStore("archives").get(id);

      request.onsuccess = () => resolve(request.result as Uint8Array | undefined);
      request.onerror = () => reject(request.error);
    });
  }

  public add(metadata: LibraryApp, archive: Uint8Array): Promise<void> {
    return new Promise((resolve, reject) => {
      const transaction = this.db.transaction(["apps", "archives"], "readwrite");
      transaction.objectStore("apps").add(metadata);
      transaction.objectStore("archives").add(archive, metadata.id);

      transaction.oncomplete = () => resolve();
      transaction.onabort = () => reject(transaction.error);
    });
  }

  public getAdditionalArchives(id: string): Promise<Uint8Array[]> {
    return new Promise((resolve, reject) => {
      const store = this.db.transaction("additionalArchives", "readonly").objectStore("additionalArchives");
      // IndexedDB sorts arrays after strings, so this includes every [id, filename] key.
      const request = store.getAll(IDBKeyRange.bound([id], [id, []]));

      request.onsuccess = () => resolve(request.result as Uint8Array[]);
      request.onerror = () => reject(request.error);
    });
  }

  public putAdditionalArchive(id: string, filename: string, bytes: Uint8Array): Promise<void> {
    return new Promise((resolve, reject) => {
      const transaction = this.db.transaction("additionalArchives", "readwrite");
      transaction.objectStore("additionalArchives").put(bytes, [id, filename]);

      transaction.oncomplete = () => resolve();
      transaction.onabort = () => reject(transaction.error);
    });
  }

  public delete(id: string): Promise<void> {
    return new Promise((resolve, reject) => {
      const transaction = this.db.transaction(["apps", "archives", "additionalArchives"], "readwrite");
      transaction.objectStore("apps").delete(id);
      transaction.objectStore("archives").delete(id);
      transaction.objectStore("additionalArchives").delete(IDBKeyRange.bound([id], [id, []]));

      transaction.oncomplete = () => resolve();
      transaction.onabort = () => reject(transaction.error);
    });
  }
}
