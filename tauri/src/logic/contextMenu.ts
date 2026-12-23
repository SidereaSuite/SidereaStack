// Which right click the window answers with no menu of the web view (SIDEREA-251).

/** Whether the right click is swallowed: in the release build, which is an app and not a web page, unless it is in a text field. */
export function suppressesContextMenu(inTextField: boolean, production: boolean): boolean {
  return production && !inTextField;
}
