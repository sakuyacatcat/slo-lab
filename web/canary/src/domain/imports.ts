import type {} from "../../wasm/target";
import "../engine/target";
import type {} from "../ui/target";
import "fast-check";

export const load = () => import("../app/target");
