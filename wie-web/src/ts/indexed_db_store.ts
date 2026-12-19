export type Upgrade = (db: IDBDatabase, transaction: IDBTransaction) => void;

export class IndexedDBConnection {
  private db: IDBDatabase;
  private reopening?: Promise<IDBDatabase>;

  private constructor(db: IDBDatabase, private openDatabase: () => Promise<IDBDatabase>) {
    this.db = db;
  }

  // Index `n` upgrades a database from version n to n + 1.
  public static async open(name: string, upgrades: Upgrade[]): Promise<IndexedDBConnection> {
    const openOnce = () => new Promise<IDBDatabase>((resolve, reject) => {
      const request = indexedDB.open(name, upgrades.length);

      request.onupgradeneeded = (event) => {
        for (const upgrade of upgrades.slice(event.oldVersion)) upgrade(request.result, request.transaction!);
      };

      request.onsuccess = (event) => {
        resolve((event.target as IDBOpenDBRequest).result);
      };

      request.onerror = (event) => {
        reject((event.target as IDBOpenDBRequest).error);
      };
    });
    const openDatabase = async () => {
      try {
        return await openOnce();
      } catch (error) {
        if (!(error instanceof DOMException) || error.name !== "UnknownError") throw error;
        // A fresh open can recover a transient backing-store error, which WebKit reports on iOS.
        return openOnce();
      }
    };
    return new IndexedDBConnection(await openDatabase(), openDatabase);
  }

  public async withTransaction<T>(
    storeNames: string | string[],
    mode: IDBTransactionMode,
    run: (transaction: IDBTransaction, resolve: (value: T) => void, reject: (reason: unknown) => void) => void,
  ): Promise<T> {
    let transaction: IDBTransaction;
    try {
      transaction = this.db.transaction(storeNames, mode);
    } catch (error) {
      if (!(error instanceof DOMException) || error.name !== "InvalidStateError") throw error;
      // A browser can close a live page's database connection.
      this.reopening ??= this.openDatabase()
        .then(db => this.db = db)
        .finally(() => { this.reopening = undefined; });
      const db = await this.reopening;
      transaction = db.transaction(storeNames, mode);
    }
    return new Promise((resolve, reject) => run(transaction, resolve, reject));
  }
}

export class IndexedDBStore {
  private constructor(private connection: IndexedDBConnection, private store_name: string) {}

  public static async open(db_name: string, store_name: string, upgrades: Upgrade[] = [db => db.createObjectStore(store_name)]): Promise<IndexedDBStore> {
    return new IndexedDBStore(await IndexedDBConnection.open(db_name, upgrades), store_name);
  }

  public get_all_keys(): Promise<IDBValidKey[]> {
    return this.connection.withTransaction(this.store_name, "readonly", (transaction, resolve, reject) => {
      const store = transaction.objectStore(this.store_name);
      const request = store.getAllKeys();

      request.onsuccess = () => {
        resolve(request.result);
      };

      request.onerror = () => {
        reject(request.error);
      };
    });
  }

  public get(key: IDBValidKey): Promise<Uint8Array | null | undefined> {
    return this.connection.withTransaction(this.store_name, "readonly", (transaction, resolve, reject) => {
      const store = transaction.objectStore(this.store_name);
      const request = store.get(key);

      request.onsuccess = () => {
        resolve(request.result);
      };

      request.onerror = () => {
        reject(request.error);
      };
    });
  }

  public set(key: IDBValidKey, data: Uint8Array): Promise<void> {
    return this.connection.withTransaction(this.store_name, "readwrite", (transaction, resolve, reject) => {
      transaction.objectStore(this.store_name).put(data, key);
      transaction.oncomplete = () => resolve();
      transaction.onabort = () => reject(transaction.error);
    });
  }

  // Files and directories share a key. A null value denotes a directory, including an empty one.
  public create_directory(key: IDBValidKey): Promise<void> {
    return this.connection.withTransaction(this.store_name, "readwrite", (transaction, resolve, reject) => {
      transaction.objectStore(this.store_name).add(null, key);
      transaction.oncomplete = () => resolve();
      transaction.onabort = () => reject(transaction.error);
    });
  }

  // Stored entries below a path also make it a directory, like the parents of host files.
  public is_directory([pid, path]: [string, string]): Promise<boolean> {
    return this.connection.withTransaction(this.store_name, "readonly", (transaction, resolve, reject) => {
      const store = transaction.objectStore(this.store_name);
      const entry = store.get([pid, path]);
      // "0" sorts right after "/", so this range holds exactly the keys under `path/`.
      const descendants = store.count(IDBKeyRange.bound([pid, `${path}/`], [pid, `${path}0`], false, true));
      transaction.oncomplete = () => resolve(entry.result === null || descendants.result > 0);
      transaction.onabort = () => reject(transaction.error);
    });
  }

  // Names directly under `path`, taken from the first segment of every key below it; an empty path is the root.
  public list([pid, path]: [string, string]): Promise<string[]> {
    return this.connection.withTransaction(this.store_name, "readonly", (transaction, resolve, reject) => {
      const prefix = path === "" ? "" : `${path}/`;
      // An array sorts after every string, so the root range holds all of this pid's keys.
      const range = IDBKeyRange.bound([pid, prefix], [pid, path === "" ? [] : `${path}0`], false, true);
      const keys = transaction.objectStore(this.store_name).getAllKeys(range);
      transaction.oncomplete = () => {
        const names = (keys.result as [string, string][]).map(([, key]) => key.slice(prefix.length).split("/")[0]);
        resolve([...new Set(names)]);
      };
      transaction.onabort = () => reject(transaction.error);
    });
  }

  public remove_directory(key: IDBValidKey): Promise<boolean> {
    return this.connection.withTransaction(this.store_name, "readwrite", (transaction, resolve, reject) => {
      const store = transaction.objectStore(this.store_name);
      const request = store.get(key);
      request.onsuccess = () => {
        if (request.result === null) store.delete(key);
      };
      transaction.oncomplete = () => resolve(request.result === null);
      transaction.onabort = () => reject(transaction.error);
    });
  }

  public update_file(key: IDBValidKey, offset: number, data?: Uint8Array): Promise<boolean> {
    return this.connection.withTransaction(this.store_name, "readwrite", (transaction, resolve, reject) => {
      const store = transaction.objectStore(this.store_name);
      const request = store.get(key);
      request.onsuccess = () => {
        const existing: Uint8Array | null | undefined = request.result;
        if (existing === null) return;
        // Without a payload the caller is truncating to the supplied length.
        const length = data === undefined ? offset : Math.max(existing?.length ?? 0, offset + data.length);
        const next = new Uint8Array(length);
        if (existing) next.set(existing.subarray(0, length));
        if (data) next.set(data, offset);
        store.put(next, key);
      };
      transaction.oncomplete = () => resolve(request.result !== null);
      transaction.onabort = () => reject(transaction.error);
    });
  }

  public rename(from: IDBValidKey, to: IDBValidKey): Promise<boolean> {
    return this.connection.withTransaction(this.store_name, "readwrite", (transaction, resolve, reject) => {
      const store = transaction.objectStore(this.store_name);
      const request = store.get(from);
      request.onsuccess = () => {
        if (request.result instanceof Uint8Array) {
          store.add(request.result, to);
          store.delete(from);
        }
      };
      transaction.oncomplete = () => resolve(request.result instanceof Uint8Array);
      transaction.onabort = () => reject(transaction.error);
    });
  }

  public delete_matching(matches: (key: IDBValidKey) => boolean): Promise<boolean> {
    return this.connection.withTransaction(this.store_name, "readwrite", (transaction, resolve, reject) => {
      const store = transaction.objectStore(this.store_name);
      const request = store.getAllKeys();
      let deleted = false;
      request.onsuccess = () => {
        for (const key of request.result) {
          if (matches(key)) {
            store.delete(key);
            deleted = true;
          }
        }
      };
      transaction.oncomplete = () => resolve(deleted);
      transaction.onabort = () => reject(transaction.error);
    });
  }

  public delete(key: IDBValidKey | IDBKeyRange): Promise<void> {
    return this.connection.withTransaction(this.store_name, "readwrite", (transaction, resolve, reject) => {
      transaction.objectStore(this.store_name).delete(key);
      transaction.oncomplete = () => resolve();
      transaction.onabort = () => reject(transaction.error);
    });
  }
}
