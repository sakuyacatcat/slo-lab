import "@cloudscape-design/global-styles/index.css";
import { createRoot } from "react-dom/client";
import {
  assess,
  batchSpec,
  defaultBatchSpec,
  defaultWebSpec,
  parseSpec,
} from "../engine/client";
import { App } from "./App";
import { createStore } from "./store";

const store = createStore(
  { assess, batchSpec, defaultBatchSpec, defaultWebSpec, parseSpec },
  {
    hash: () => location.hash,
    // 共有された Spec は URL の # の後ろに置く。# の後ろはサーバーに送られない。
    replaceHash: (hash) => {
      history.replaceState(null, "", hash);
    },
    later: (run, milliseconds) => {
      const timer = setTimeout(run, milliseconds);
      return () => {
        clearTimeout(timer);
      };
    },
  },
);

const root = document.createElement("div");
document.body.append(root);
createRoot(root).render(<App store={store} />);
store.start();
