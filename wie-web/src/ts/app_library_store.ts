import { validateAdditionalArchive } from "@pkg";

import type { LibraryApp } from "./backend";
import { t } from "./i18n";

export class AppLibraryStore {
  private constructor(private readonly db: IDBDatabase) {}

  public static open(): Promise<AppLibraryStore> {
    return new Promise((resolve, reject) => {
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

  public getApp(id: string): Promise<{ app: LibraryApp; archive: Uint8Array; additionalArchives: Uint8Array[] }> {
    return new Promise((resolve, reject) => {
      const transaction = this.db.transaction(["apps", "archives", "additionalArchives"], "readonly");
      const app = transaction.objectStore("apps").get(id);
      const archive = transaction.objectStore("archives").get(id);
      // IndexedDB sorts arrays after strings, so this includes every [id, filename] key.
      const additionalArchives = transaction.objectStore("additionalArchives").getAll(IDBKeyRange.bound([id], [id, []]));

      transaction.oncomplete = () => {
        if (!app.result || !archive.result) {
          reject(new Error(t("appFileMissing")));
          return;
        }
        resolve({ app: app.result, archive: archive.result, additionalArchives: additionalArchives.result });
      };
      transaction.onabort = () => reject(transaction.error);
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

  public installAdditionalArchive(id: string, filename: string, bytes: Uint8Array): Promise<void> {
    return new Promise((resolve, reject) => {
      const transaction = this.db.transaction(["apps", "additionalArchives"], "readwrite");
      const app = transaction.objectStore("apps").get(id);
      app.onsuccess = () => {
        try {
          if (!app.result) throw new Error(t("appFileMissing"));
          validateAdditionalArchive((app.result as LibraryApp).filename, bytes);
          transaction.objectStore("additionalArchives").put(bytes, [id, filename]);
        } catch (error) {
          transaction.abort();
          reject(error);
        }
      };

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
