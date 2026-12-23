// The link of a help page to the app (SIDEREA-276). The pages of the help have no way to call the app, so this script talks through the
// address the app answers for them: it reports whether the window's history has a page before and after (the Help menu greys Back and
// Forward out by that), and it gives the help window the keys of its menu where the system menu is not there for it (Windows and Linux).
// On the Mac the system menu has the keys and runs the commands; handling them here too would run each twice.
(function () {
  if (window.__helpBridge) return;
  window.__helpBridge = true;

  var REPORT = "/__help/state";
  var STORE = "siderea-help-position";
  var mac = /Mac/i.test(navigator.platform || navigator.userAgent || "");
  var navigation = window.navigation && typeof window.navigation.canGoBack === "boolean" ? window.navigation : null;

  function report(back, forward) {
    try {
      fetch(REPORT + "?back=" + (back ? 1 : 0) + "&forward=" + (forward ? 1 : 0) + "&t=" + Date.now(), { cache: "no-store" });
    } catch (error) {
      // The app is not listening (the page is open in a browser): nothing to tell.
    }
  }

  var position = { index: 0, last: 0 };

  function save() {
    try {
      window.sessionStorage.setItem(STORE, JSON.stringify(position));
    } catch (error) {
      // Without storage a page loaded later starts counting again.
    }
  }

  function stamp(state, index) {
    var copy = {};
    if (state && typeof state === "object") for (var key in state) copy[key] = state[key];
    copy.__helpIndex = index;
    return copy;
  }

  function update() {
    save();
    report(position.index > 0, position.index < position.last);
  }

  if (navigation) {
    navigation.addEventListener("currententrychange", function () {
      report(navigation.canGoBack, navigation.canGoForward);
    });
    report(navigation.canGoBack, navigation.canGoForward);
  } else {
    // No Navigation API: the entries are counted. Every entry carries its number in its state; a page that is loaded without one is
    // a new entry after the one before it.
    var saved = null;
    try {
      saved = JSON.parse(window.sessionStorage.getItem(STORE) || "null");
    } catch (error) {
      saved = null;
    }
    var state = window.history.state;
    if (state && typeof state === "object" && typeof state.__helpIndex === "number") {
      position.index = state.__helpIndex;
      position.last = saved && typeof saved.last === "number" ? Math.max(saved.last, position.index) : position.index;
    } else {
      position.index = saved && typeof saved.index === "number" ? saved.index + 1 : 0;
      position.last = position.index;
      window.history.replaceState(stamp(state, position.index), "");
    }

    var push = window.history.pushState;
    var replace = window.history.replaceState;
    window.history.pushState = function (state, title, url) {
      position.index += 1;
      position.last = position.index;
      push.call(window.history, stamp(state, position.index), title, url);
      update();
    };
    window.history.replaceState = function (state, title, url) {
      replace.call(window.history, stamp(state, position.index), title, url);
    };
    window.addEventListener("popstate", function (event) {
      var now = event.state;
      if (now && typeof now === "object" && typeof now.__helpIndex === "number") {
        position.index = now.__helpIndex;
      } else {
        // An entry the script did not make (a link to an anchor): it counts as a new one.
        position.index += 1;
        position.last = position.index;
        replace.call(window.history, stamp(now, position.index), "");
      }
      update();
    });
    update();
  }

  // Find searches the docs: the search of the site, as its own button opens it.
  function find() {
    var button = document.querySelector("#local-search button, .VPNavBarSearch button, button.DocSearch");
    if (button) {
      button.click();
      return;
    }
    document.dispatchEvent(new KeyboardEvent("keydown", { key: "k", ctrlKey: !mac, metaKey: mac, bubbles: true }));
  }
  window.__helpFind = find;

  if (!mac) {
    window.addEventListener(
      "keydown",
      function (event) {
        var plain = !event.ctrlKey && !event.metaKey && !event.shiftKey;
        if (event.altKey && plain && event.key === "ArrowLeft") {
          event.preventDefault();
          window.history.back();
        } else if (event.altKey && plain && event.key === "ArrowRight") {
          event.preventDefault();
          window.history.forward();
        } else if (event.ctrlKey && !event.altKey && !event.metaKey && !event.shiftKey && (event.key === "f" || event.key === "F")) {
          event.preventDefault();
          find();
        }
      },
      true,
    );
  }
})();
