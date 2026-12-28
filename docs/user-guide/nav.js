// Both sections ship together. Resolve links from this script so the same
// pages work in the installer, in a checkout and under a Pages subpath.
"use strict";

const searchIcon = "M16 16L21 21M18 10.5A7.5 7.5 0 1 1 3 10.5 7.5 7.5 0 1 1 18 10.5Z";

const GUIDE_TASKS = [
  ["index.html", "Start here", "M3 10L12 3 21 10V21H15V14H9V21H3Z"],
  ["open-logs.html", "Open logs", "M2 6Q2 4 4 4H9L12 7H20Q22 7 22 9V18Q22 20 20 20H4Q2 20 2 18ZM2 10H22"],
  ["follow-a-log.html", "Follow a log", "M3 5H11M3 10H9M16 5V16M12 12L16 16 20 12M3 20H21"],
  ["search.html", "Search", searchIcon],
  ["highlight-lines.html", "Highlight lines", "M6 14L15 3 21 8 12 19ZM6 14L4 20 12 19M12 7L18 12M3 22H17"],
  ["bookmarks.html", "Bookmarks and notes", "M6 4Q6 3 7 3H17Q18 3 18 4V21L12 17 6 21Z"],
  ["export-evidence.html", "Export evidence", "M10 5H5Q3 5 3 7V19Q3 21 5 21H17Q19 21 19 19V14M11 13L21 3M13 3H21V11"],
  ["workspaces.html", "Workspaces", "M3 4H21V20H3ZM3 9H21M10 9V20"],
  ["set-up-a-source.html", "Set up a source", "M3 6H8M12 6H21M3 12H13M17 12H21M3 18H6M10 18H21M9 4H11V8H9ZM14 10H16V14H14ZM7 16H9V20H7Z"],
  ["timeline.html", "Timeline", "M3 12H21M5 12V8M12 12V16M19 12V8M3 4H7V8H3ZM10 16H14V20H10ZM17 4H21V8H17Z"],
  ["events-chart.html", "Events chart", "M3 3V21H22M8 17V12M13 17V5M18 17V9"],
  ["metrics-chart.html", "Metrics chart", "M2 13H7L10 4 14 20 17 11H22"],
  ["own-profile.html", "Custom profiles", "M9 3Q6 3 6 6V9Q6 12 3 12Q6 12 6 15V18Q6 21 9 21M15 3Q18 3 18 6V9Q18 12 21 12Q18 12 18 15V18Q18 21 15 21"],
  ["keyboard.html", "Keyboard shortcuts", "M2 5H22V19H2ZM6 9H6.2M10 9H10.2M14 9H14.2M18 9H18.2M8 12H8.2M12 12H12.2M16 12H16.2M8 15H16"],
  ["troubleshooting.html", "Troubleshooting", "M22 12A10 10 0 1 1 2 12 10 10 0 1 1 22 12ZM9 9A3 3 0 1 1 13 12Q12 12.5 12 14M12 17H12.1"],
];

const REFERENCE = [
  ["index.html", "Overview", "M3 3H10V10H3ZM14 3H21V10H14ZM3 14H10V21H3ZM14 14H21V21H14Z"],
  ["architecture.html", "Architecture", "M2 7L12 2 22 7 12 12ZM2 12L12 17 22 12M2 17L12 22 22 17"],
  ["parser-profiles.html", "Parser profiles", "M8 3H4V21H8M16 3H20V21H16M9 9H15M9 15H13"],
  ["performance.html", "Performance", "M3 18A10 10 0 1 1 21 18ZM12 14L17 9"],
  ["security.html", "Security and privacy", "M12 2L21 5V11Q21 18 12 22Q3 18 3 11V5ZM8 12L11 15 16 9"],
  ["file-formats.html", "File formats", "M5 3H14L19 8V21H5ZM14 3V8H19M9 12H15M9 16H15"],
  ["glossary.html", "Glossary", "M12 6Q7 3 2 5V19Q7 17 12 20Q17 17 22 19V5Q17 3 12 6V20"],
];

function element(tag, text, className) {
  const node = document.createElement(tag);
  if (text) node.textContent = text;
  if (className) node.className = className;
  return node;
}

function link(url, title) {
  const anchor = element("a", title);
  anchor.href = url;
  return anchor;
}

function glyph(path) {
  const ns = "http://www.w3.org/2000/svg";
  const svg = document.createElementNS(ns, "svg");
  svg.setAttribute("viewBox", "0 0 24 24");
  svg.setAttribute("aria-hidden", "true");
  const line = document.createElementNS(ns, "path");
  line.setAttribute("d", path);
  svg.append(line);
  return svg;
}

const main = document.querySelector("main");
const nav = document.querySelector(".tasks");
const base = new URL("../", document.currentScript.src);
const here = new URL(location.pathname.endsWith("/") ? "index.html" : location.pathname, location.href);
const toggle = element("button", "", "menu");
toggle.setAttribute("aria-label", "Browse topics");
toggle.append(glyph("M3 6H21M3 12H21M3 18H21"));
toggle.popoverTargetElement = nav;
nav.setAttribute("aria-label", "Topics");
nav.replaceChildren();

const header = element("nav", "", "masthead");
header.setAttribute("aria-label", "Documentation");
const brand = link(new URL("user-guide/index.html", base), "logsy");
brand.className = "brand";
const icon = element("img");
icon.src = new URL("user-guide/images/logsy-32.png", base);
icon.alt = "";
brand.prepend(icon);
brand.append(element("span", "."), element("small", "Docs"));
header.append(brand);
nav.before(header);

const pages = [];
const sections = [
  ["user-guide", "User guide", GUIDE_TASKS, {
    "index.html": "Getting started", "search.html": "Find and save",
    "set-up-a-source.html": "Analysis", "keyboard.html": "Help",
  }],
  ["how-it-works", "How Logsy works", REFERENCE, { "index.html": "Technical reference" }],
];
for (const [folder, title, items, groups] of sections) {
  const root = new URL(folder + "/", base);
  const tab = link(new URL("index.html", root), title);
  const active = here.href.startsWith(root.href);
  if (active) tab.setAttribute("aria-current", "true");
  header.append(tab);
  let list;
  for (const [file, label, path] of items) {
    const page = link(new URL(file, root), label);
    page.prepend(glyph(path));
    page.dataset.section = title;
    pages.push(page);
    if (!active) continue;
    if (groups[file]) {
      list = element("ul");
      nav.append(element("div", groups[file], "group"), list);
    }
    if (page.href === here.href) {
      page.setAttribute("aria-current", "page");
    }
    const item = element("li");
    item.append(page);
    list.append(item);
  }
}

const find = element("button", "", "find");
find.setAttribute("aria-label", "Find a topic");
find.append(glyph(searchIcon), element("span", "Find a topic"), element("kbd", "Ctrl K"));
const repo = link("https://github.com/killua-debug-zoldyck/logsy", "GitHub ↗");
repo.className = "repo";
header.append(find, repo, toggle);

const current = pages.findIndex(page => page.hasAttribute("aria-current"));

const headings = main.querySelectorAll("h2");
const contents = element("nav", "", "toc");
contents.setAttribute("aria-label", "On this page");
for (const heading of headings) {
  heading.tabIndex = -1;
  contents.append(link("#" + heading.id, heading.textContent));
}

function responsive(query, update) {
  const media = matchMedia(query);
  media.addEventListener("change", () => update(media.matches));
  update(media.matches);
}

responsive("(min-width: 60rem)", wide => {
  nav.popover = wide ? null : "auto";
  toggle.hidden = wide;
  if (wide && current >= 0) {
    const page = pages[current];
    if (page.offsetTop + page.offsetHeight > nav.clientHeight) {
      nav.scrollTop = page.offsetTop - nav.clientHeight / 2;
    }
  }
});

if (current >= 0 && !main.classList.contains("start") && headings.length > 1) {
  pages[current].after(contents);
  contents.addEventListener("click", () => {
    if (nav.matches(":popover-open")) nav.hidePopover();
  });
  const links = contents.querySelectorAll("a");
  let marked;
  function markSection() {
    const atEnd = Math.ceil(scrollY + innerHeight) >= document.documentElement.scrollHeight;
    let active = -1;
    let row;
    headings.forEach((heading, index) => {
      if (!heading.getClientRects().length) return;
      const top = heading.getBoundingClientRect().top;
      if (!atEnd && top > innerHeight / 3) return;
      // Adjacent diagrams can share a row. Keep the chosen section active.
      if (top !== row || heading.matches(":target")) active = index;
      row = top;
    });
    if (marked === links[active]) return;
    marked?.removeAttribute("aria-current");
    marked = links[active];
    marked?.setAttribute("aria-current", "location");
    if (marked && toggle.hidden) {
      const offset = marked.offsetTop - nav.scrollTop;
      if (offset < 0 || offset + marked.offsetHeight > nav.clientHeight) {
        nav.scrollTop = marked.offsetTop - nav.clientHeight / 2;
      }
    }
  }
  document.addEventListener("scroll", markSection, { passive: true });
  // Filtering a table or opening a disclosure can move headings without scrolling.
  new ResizeObserver(markSection).observe(main);
  window.addEventListener("resize", markSection);
  window.addEventListener("hashchange", markSection);
  markSection();
}

// Preserve real table headers. Repeat them visually beside stacked cells.
for (const table of main.querySelectorAll("table")) {
  const labels = Array.from(table.rows[0].cells, cell => cell.textContent);
  for (const cell of table.querySelectorAll("td")) {
    cell.dataset.label = labels[cell.cellIndex];
  }
  table.classList.add("stackable");
}


// Keep the original image link usable without scripting and for opening tabs.
for (const anchor of main.querySelectorAll("main:not(.start) .shot a")) {
  anchor.setAttribute("aria-haspopup", "dialog");
  anchor.addEventListener("click", event => {
    if (event.ctrlKey || event.metaKey || event.shiftKey || event.altKey) return;
    event.preventDefault();
    const viewer = element("dialog", "", "viewer");
    viewer.setAttribute("aria-label", "Enlarged screenshot");
    const original = anchor.querySelector("img");
    const image = original.cloneNode();
    viewer.style.width = (original.naturalWidth * 1.5 + 34) + "px";
    const close = element("button", "Close ×");
    viewer.append(image, close, link(anchor.href, "Open original image ↗"));
    viewer.addEventListener("click", e => {
      if (e.target !== viewer.querySelector("a")) viewer.close();
    });
    viewer.addEventListener("close", () => viewer.remove());
    document.body.append(viewer);
    viewer.showModal();
  });
}

// Match page titles locally, including when Help opens via file://.
const dialog = element("dialog");
dialog.setAttribute("aria-label", "Find a topic");
const field = element("input");
field.type = "search";
field.placeholder = "Find a topic…";
field.setAttribute("aria-label", "Find a topic");
const closeButton = element("button", "Close");
const results = element("div", "", "results");
dialog.append(field, closeButton, results);
document.body.append(dialog);

function filterTopics() {
  const words = field.value.toLowerCase().trim().split(/\s+/);
  results.replaceChildren();
  for (const page of pages) {
    const name = page.textContent + " " + page.dataset.section;
    if (!words.every(word => name.toLowerCase().includes(word))) continue;
    const result = link(page.href, page.textContent);
    result.append(element("small", page.dataset.section));
    results.append(result);
  }
  if (!results.childElementCount) results.append(element("p", "No matching topics."));
}

function openFinder() {
  field.value = "";
  filterTopics();
  dialog.showModal();
  field.focus();
  results.scrollTop = 0;
}

find.addEventListener("click", openFinder);
closeButton.addEventListener("click", () => dialog.close());
results.addEventListener("click", event => {
  if (event.target.closest("a")) dialog.close();
});
results.addEventListener("keydown", event => {
  if (event.key === "ArrowDown" || event.key === "ArrowUp") {
    event.preventDefault();
    if (event.key === "ArrowDown") event.target.nextElementSibling?.focus();
    else (event.target.previousElementSibling || field).focus();
  }
});
field.addEventListener("input", filterTopics);
field.addEventListener("keydown", event => {
  if (event.key === "Enter") results.querySelector("a")?.click();
  if (event.key === "ArrowDown") {
    event.preventDefault();
    results.querySelector("a")?.focus();
  }
});
document.addEventListener("keydown", event => {
  if ((event.ctrlKey || event.metaKey) && event.key.toLowerCase() === "k") {
    event.preventDefault();
    if (!dialog.open) openFinder();
  }
});
