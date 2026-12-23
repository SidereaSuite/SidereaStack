// The question before the app ends with unsaved frame changes (Swift: `applicationShouldTerminate`). Switching to another project saves first,
// without a question. The first button is the one Return presses: Save where that loses nothing else, otherwise Cancel; a button that throws
// work away is never the first.

export type SaveAnswer = "save" | "discard" | "cancel";

export interface QuestionButton {
  answer: SaveAnswer;
  /** The catalog key of the label. */
  label: "Save" | "Cancel" | "Don’t Save" | "Save and Quit" | "Discard and Quit";
  isDestructive: boolean;
}

/** The buttons in the order they are drawn; `losesMore` is true while frames are still being added (quitting stops that). */
export function questionButtons(losesMore: boolean): QuestionButton[] {
  return losesMore
    ? [
        { answer: "cancel", label: "Cancel", isDestructive: false },
        { answer: "save", label: "Save and Quit", isDestructive: false },
        { answer: "discard", label: "Discard and Quit", isDestructive: true },
      ]
    : [
        { answer: "save", label: "Save", isDestructive: false },
        { answer: "cancel", label: "Cancel", isDestructive: false },
        { answer: "discard", label: "Don’t Save", isDestructive: true },
      ];
}

/** What a key answers: Escape cancels, Return presses the first button. Return never throws the changes away. */
export function saveQuestionKey(key: string, losesMore: boolean): SaveAnswer | null {
  if (key === "Escape") return "cancel";
  if (key === "Enter") return questionButtons(losesMore)[0].answer;
  return null;
}
