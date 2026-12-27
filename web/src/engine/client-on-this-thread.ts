/**
 * テストで client.ts を使うための準備。Node には Web Worker がないので、worker.ts を同じスレッドで動かす。
 *
 * worker.ts は読み込まれるとすぐに init() を呼ぶ。Wasm は、その前に読み込んでおく。
 */
export async function clientOnThisThread() {
  Object.assign(globalThis, {
    self: globalThis,
    onmessage: null,
    reportError: (error: unknown) => {
      throw error;
    },
    Worker: class {
      postMessage(data: string, ports: MessagePort[]) {
        self.onmessage?.(new MessageEvent("message", { data, ports }));
      }
    },
  });
  await import("./worker");
  return import("./client");
}
