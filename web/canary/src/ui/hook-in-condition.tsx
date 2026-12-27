// react-hooks/rules-of-hooks
import { useState } from "react";

export function Conditional({ on }: { readonly on: boolean }) {
  if (on) {
    const [count] = useState(0);
    return <p>{count}</p>;
  }
  return null;
}
