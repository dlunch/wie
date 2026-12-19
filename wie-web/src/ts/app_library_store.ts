import type { LibraryApp } from "./backend";
import { IndexedDBConnection, type Upgrade } from "./indexed_db_store";

const UPGRADES: Upgrade[] = [
  // v1: create the app metadata and archive stores.
  db => {
    db.createObjectStore("apps", { keyPath: "id" });
    db.createObjectStore("archives");
  },
  // v2: add the additional archive store.
  db => db.createObjectStore("additionalArchives"),
];

export class AppLibraryStore {
  private constructor(private readonly connection: IndexedDBConnection) {}

  public static async open(): Promise<AppLibraryStore> {
    return new AppLibraryStore(await IndexedDBConnection.open("wie_app_library", UPGRADES));
  }

  public list(): Promise<LibraryApp[]> {
    return this.connection.withTransaction("apps", "readonly", (transaction, resolve, reject) => {
      const request = transaction.objectStore("apps").getAll();

      request.onsuccess = () => {
        const apps = request.result as LibraryApp[];
        apps.sort((left, right) => left.addedAt - right.addedAt || left.id.localeCompare(right.id));
        resolve(apps);
      };
      request.onerror = () => reject(request.error);
    });
  }

  public getApp(id: string): Promise<LibraryApp | undefined> {
    return this.connection.withTransaction("apps", "readonly", (transaction, resolve, reject) => {
      const request = transaction.objectStore("apps").get(id);

      request.onsuccess = () => resolve(request.result as LibraryApp | undefined);
      request.onerror = () => reject(request.error);
    });
  }

  public getArchive(id: string): Promise<Uint8Array | undefined> {
    return this.connection.withTransaction("archives", "readonly", (transaction, resolve, reject) => {
      const request = transaction.objectStore("archives").get(id);

      request.onsuccess = () => resolve(request.result as Uint8Array | undefined);
      request.onerror = () => reject(request.error);
    });
  }

  public add(metadata: LibraryApp, archive: Uint8Array): Promise<void> {
    return this.connection.withTransaction(["apps", "archives"], "readwrite", (transaction, resolve, reject) => {
      transaction.objectStore("apps").add(metadata);
      transaction.objectStore("archives").add(archive, metadata.id);

      transaction.oncomplete = () => resolve();
      transaction.onabort = () => reject(transaction.error);
    });
  }

  public getAdditionalArchives(id: string): Promise<Uint8Array[]> {
    return this.connection.withTransaction("additionalArchives", "readonly", (transaction, resolve, reject) => {
      const store = transaction.objectStore("additionalArchives");
      // IndexedDB sorts arrays after strings, so this includes every [id, filename] key.
      const request = store.getAll(IDBKeyRange.bound([id], [id, []]));

      request.onsuccess = () => resolve(request.result as Uint8Array[]);
      request.onerror = () => reject(request.error);
    });
  }

  public putAdditionalArchive(id: string, filename: string, bytes: Uint8Array): Promise<void> {
    return this.connection.withTransaction("additionalArchives", "readwrite", (transaction, resolve, reject) => {
      transaction.objectStore("additionalArchives").put(bytes, [id, filename]);

      transaction.oncomplete = () => resolve();
      transaction.onabort = () => reject(transaction.error);
    });
  }

  public delete(id: string): Promise<void> {
    return this.connection.withTransaction(["apps", "archives", "additionalArchives"], "readwrite", (transaction, resolve, reject) => {
      transaction.objectStore("apps").delete(id);
      transaction.objectStore("archives").delete(id);
      transaction.objectStore("additionalArchives").delete(IDBKeyRange.bound([id], [id, []]));

      transaction.oncomplete = () => resolve();
      transaction.onabort = () => reject(transaction.error);
    });
  }
}
