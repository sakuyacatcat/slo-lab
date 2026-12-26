import { echo } from "../engine/client";

const output = document.createElement("output");
document.body.append(output);

echo({ text: '往復 "echo" 🔁', count: 3 }).then(
  (response) => {
    output.textContent = JSON.stringify(response);
  },
  (error: unknown) => {
    output.textContent = String(error);
  },
);
