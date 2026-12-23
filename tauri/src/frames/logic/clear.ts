// The question before Clear Project (SIDEREA-274; Swift: `presentClearProjectAlert`): what the project loses, listed from the numbers Rust gives.

import { t } from "../../i18n";
import { bytesText } from "../../stack/logic/format";
import type { ClearSummary } from "../types";

export interface ClearQuestion {
  title: string;
  message: string;
  button: string;
}

/** The title, the list of what goes and the button of the question; the project's frame files, results and exports are named as staying. */
export function clearQuestion(projectName: string, summary: ClearSummary): ClearQuestion {
  const lines = [t("This removes from the project:")];
  for (const entry of summary.frames) lines.push("• " + t("%@: %lld", entry.name, entry.count));
  if (summary.frames.length === 0) lines.push("• " + t("No frames"));
  lines.push("• " + t("Master frames of the project (deleted from its folder): %lld", summary.masters));
  lines.push("• " + t("Cache (deleted): %@", bytesText(summary.cacheBytes)));
  lines.push("", t("Sessions, chosen masters and the reference frame go with the frames. The frame files themselves, the results, the exports and the project's name and settings stay. This cannot be undone."));
  return { title: t("Clear “%@”?", projectName), message: lines.join("\n"), button: t("Clear Project") };
}
