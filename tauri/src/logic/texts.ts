// The texts of the start dialog, the settings window and the dialogs of SIDEREA-250, in one place. A text is read when it is shown
// (`get`), so it follows the language of the window; a text with a value in it is a function of that value. The keys are in
// `../locales/{en,de}.json`.

import { decimalText, t } from "../i18n";

export const TEXTS = {
  start: {
    get title(): string {
      return t("Siderea Stack");
    },
    get tagline(): string {
      return t("Everything you create is kept in a project folder.");
    },
    get continueLast(): string {
      return t("Continue Last Project");
    },
    get newProject(): string {
      return t("New Project…");
    },
    get openProject(): string {
      return t("Open Project…");
    },
    get openImage(): string {
      return t("Open Image…");
    },
    get recent(): string {
      return t("Recent Projects");
    },
    get noRecent(): string {
      return t("No recent projects yet.");
    },
    get unavailable(): string {
      return t("Project not available");
    },
    forget: (name: string): string => t("Remove %@ from list", name),
    whatsNew: (version: string): string => t("New in %@", version),
    get seeAll(): string {
      return t("See All Changes");
    },
    get noNews(): string {
      return t("No news for this version.");
    },
  },
  project: {
    get newTitle(): string {
      return t("New Project");
    },
    get openTitle(): string {
      return t("Open Project");
    },
    get saveAsTitle(): string {
      return t("Save Project As");
    },
    get saved(): string {
      return t("Project saved");
    },
    opened: (name: string): string => t("Opened project %@", name),
    get noWindows(): string {
      return t("The project has no saved windows yet.");
    },
  },
  editProject: {
    get openTitle(): string {
      return t("Open Edit Project");
    },
    get saveTitle(): string {
      return t("Save Edit Project");
    },
    saved: (name: string): string => t("Saved %@", name),
  },
  snapshot: {
    get title(): string {
      return t("Save Snapshot");
    },
    get name(): string {
      return t("Name");
    },
    get location(): string {
      return t("Location");
    },
    get choose(): string {
      return t("Choose…");
    },
    get openAfter(): string {
      return t("Open the copy right away");
    },
    get exists(): string {
      return t("A file with this name already exists in this folder.");
    },
    get badName(): string {
      return t("This name cannot be used for a file.");
    },
    get save(): string {
      return t("Save");
    },
    get cancel(): string {
      return t("Cancel");
    },
    saved: (name: string): string => t("Saved snapshot %@", name),
  },
  graxpert: {
    get missingTitle(): string {
      return t("GraXpert was not found.");
    },
    get missingBody(): string {
      return t("Siderea Stack looked in the usual places. Install GraXpert, or choose the program in the settings.");
    },
    get download(): string {
      return t("Download GraXpert");
    },
    get copyLink(): string {
      return t("Copy link");
    },
    get close(): string {
      return t("Close");
    },
    get sent(): string {
      return t("Opened in GraXpert");
    },
    get waiting(): string {
      return t("Opened in GraXpert, waiting for the result…");
    },
    get stopped(): string {
      return t("Stopped waiting for GraXpert.");
    },
    get received(): string {
      return t("GraXpert result opened in a new window.");
    },
  },
  // The questions before edits are discarded (the texts of the Swift app: `confirmLeavingProject`, `requestClose`, `applicationShouldTerminate`).
  discard: {
    get cancel(): string {
      return t("Cancel");
    },
    leaveProject: {
      get title(): string {
        return t("Close Images Without Saving?");
      },
      get message(): string {
        return t("Some images have edits that were neither exported nor saved as an edit project or session. Switching the project closes all images and discards them.");
      },
      get confirm(): string {
        return t("Discard Images");
      },
    },
    replaceWindows: {
      get title(): string {
        return t("Close Images Without Saving?");
      },
      get message(): string {
        return t("Some images have edits that were neither exported nor saved as an edit project or session. Opening a session closes all images and discards them.");
      },
      get confirm(): string {
        return t("Discard Images");
      },
    },
    closeWindow: {
      get title(): string {
        return t("Close Without Saving?");
      },
      get message(): string {
        return t("This image has edits that were neither exported nor saved as an edit project or session. Closing the window discards them.");
      },
      get confirm(): string {
        return t("Close");
      },
    },
    quit: {
      get title(): string {
        return t("Quit Without Saving?");
      },
      get message(): string {
        return t("Some images have edits that were neither exported nor saved as an edit project or session. Quitting discards them.");
      },
      get confirm(): string {
        return t("Quit");
      },
    },
  },
  desktopRemoval: {
    title: (name: string): string => t("Remove %@?", name),
    question: (count: number): string => t("%lld images are still on this desktop. Where should they go?", count),
    get groupLabel(): string {
      return t("Where the images go");
    },
    moveTo: (name: string): string => t("Move to %@", name),
    get discard(): string {
      return t("Discard Images");
    },
    unsaved: (count: number): string => t("%lld images have unsaved steps. They will be lost.", count),
    get cancel(): string {
      return t("Cancel");
    },
    get moveAndRemove(): string {
      return t("Move and Remove");
    },
    get discardAndRemove(): string {
      return t("Discard and Remove");
    },
  },
  viewer: {
    get sent(): string {
      return t("Sent to Siderea Viewer through iCloud Drive.");
    },
  },
  menu: {
    get openRecent(): string {
      return t("Open Recent Project");
    },
    get switchProject(): string {
      return t("Switch Project…");
    },
    get saveSnapshot(): string {
      return t("Save Snapshot");
    },
    get saveSnapshotAs(): string {
      return t("Save Snapshot As…");
    },
  },
  settings: {
    get title(): string {
      return t("Settings");
    },
    get appearanceGroup(): string {
      return t("Appearance");
    },
    get appearance(): string {
      return t("Appearance");
    },
    get textSize(): string {
      return t("Text Size");
    },
    get language(): string {
      return t("Language");
    },
    get imagesGroup(): string {
      return t("Images");
    },
    get autoStretchOnOpen(): string {
      return t("Auto-stretch new images");
    },
    get linkChannelsOnOpen(): string {
      return t("Link channels");
    },
    get livePreview(): string {
      return t("Live preview by default");
    },
    get livePreviewMaxDimension(): string {
      return t("Preview size");
    },
    get histogramLogScale(): string {
      return t("Logarithmic scale");
    },
    get showResourceUsage(): string {
      return t("Show system usage");
    },
    get stackingGroup(): string {
      return t("Stacking");
    },
    get masterLibraryFolder(): string {
      return t("Master library folder");
    },
    get mirrorResults(): string {
      return t("Mirror results to iCloud Drive");
    },
    get computeThreads(): string {
      return t("Compute threads");
    },
    get computeThreadsNote(): string {
      return t("Takes effect fully after a restart.");
    },
    get mosaicMemory(): string {
      return t("Largest mosaic");
    },
    get toolsGroup(): string {
      return t("GraXpert");
    },
    get graxpertPath(): string {
      return t("GraXpert program");
    },
    get graxpertExchangeFolder(): string {
      return t("Exchange folder");
    },
    get none(): string {
      return t("Automatic");
    },
    get choose(): string {
      return t("Choose…");
    },
    get reset(): string {
      return t("Use automatic");
    },
    pixels: (value: number): string => t("%lld px", value),
    gigabytes: (value: number): string => t("%@ GB", Number.isInteger(value) ? String(value) : decimalText(value, 1)),
    percent: (value: number): string => t("%lld %%", value),
  },
} as const;
