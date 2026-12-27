// Both sections ship together. Resolve links from this script so the same
// pages work in the installer, in a checkout and under a Pages subpath.
"use strict";

const GUIDE_TASKS = [
  ["index.html", "Start here"],
  ["open-logs.html", "Open logs"],
  ["follow-a-log.html", "Follow a log"],
  ["search.html", "Search"],
  ["highlight-lines.html", "Highlight lines"],
  ["bookmarks.html", "Bookmarks and notes"],
  ["export-evidence.html", "Export evidence"],
  ["workspaces.html", "Workspaces"],
  ["set-up-a-source.html", "Set up a source"],
  ["timeline.html", "Timeline"],
  ["events-chart.html", "Events chart"],
  ["metrics-chart.html", "Metrics chart"],
  ["own-profile.html", "Custom profiles"],
  ["keyboard.html", "Keyboard shortcuts"],
  ["troubleshooting.html", "Troubleshooting"],
];

const REFERENCE = [
  ["index.html", "Overview"],
  ["architecture.html", "Architecture"],
  ["parser-profiles.html", "Parser profiles"],
  ["performance.html", "Performance"],
  ["security.html", "Security and privacy"],
  ["file-formats.html", "File formats"],
  ["glossary.html", "Glossary"],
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

const main = document.querySelector("main");
const lead = main.querySelector(".lead");
const nav = document.querySelector(".tasks");
const base = new URL("../", document.currentScript.src);
const here = new URL(location.pathname.endsWith("/") ? "index.html" : location.pathname, location.href);
const menu = element("details");
const toggle = element("summary", "Menu");
menu.append(toggle);

const brand = link(new URL("user-guide/index.html", base), "logsy");
brand.className = "brand";
const icon = element("img");
icon.src = new URL("user-guide/images/logsy-32.png", base);
icon.alt = "";
brand.prepend(icon);
brand.append(element("span", "."), element("small", "Docs"));
nav.setAttribute("aria-label", "Documentation");
nav.replaceChildren(brand, menu);

const pages = [];
for (const [folder, title, items] of [
  ["user-guide", "Using Logsy", GUIDE_TASKS],
  ["how-it-works", "How Logsy works", REFERENCE],
]) {
  const list = element("ul");
  for (const [file, label] of items) {
    const page = link(new URL(folder + "/" + file, base), label);
    if (page.href === here.href) {
      page.setAttribute("aria-current", "page");
      main.prepend(element("div", main.querySelector("h1").textContent === title ? label : title, "section-name"));
    }
    const item = element("li");
    item.append(page);
    list.append(item);
    pages.push(page);
  }
  menu.append(element("div", title, "group"), list);
}

const current = pages.findIndex(page => page.hasAttribute("aria-current"));
const pager = element("nav", "", "next");
pager.setAttribute("aria-label", "Adjacent pages");
for (const [page, direction] of [[pages[current - 1], "Previous"], [pages[current + 1], "Next"]]) {
  if (!page) continue;
  const anchor = link(page.href, page.textContent);
  anchor.rel = direction === "Next" ? "next" : "prev";
  anchor.prepend(element("small", direction));
  pager.append(anchor);
}
main.append(pager);

const headings = main.querySelectorAll("h2");
const contents = element("nav", "", "toc");
contents.setAttribute("aria-label", "On this page");
const outline = element("details");
outline.append(element("summary", "On this page"));
for (const heading of headings) {
  heading.tabIndex = -1;
  outline.append(link("#" + heading.id, heading.textContent));
}
contents.append(outline);

function responsive(query, update) {
  const media = matchMedia(query);
  media.addEventListener("change", () => update(media.matches));
  update(media.matches);
}

responsive("(min-width: 60rem)", wide => {
  menu.open = wide;
  toggle.hidden = wide;
  if (wide && current >= 0) {
    const page = pages[current];
    if (page.offsetTop + page.offsetHeight > nav.clientHeight) {
      nav.scrollTop = page.offsetTop - nav.clientHeight / 2;
    }
  }
});
menu.addEventListener("keydown", event => {
  if (event.key === "Escape" && !toggle.hidden) {
    menu.open = false;
    toggle.focus();
  }
});

if (headings.length > 1) {
  responsive("(min-width: 76rem)", wide => {
    outline.open = wide;
    if (wide) main.before(contents);
    else lead.after(contents);
  });
  const links = outline.querySelectorAll("a");
  let marked;
  function markSection() {
    const atEnd = Math.ceil(scrollY + innerHeight) >= document.documentElement.scrollHeight;
    let active = -1;
    headings.forEach((heading, index) => {
      if (atEnd || heading.getBoundingClientRect().top <= innerHeight / 3) active = index;
    });
    if (marked === links[active]) return;
    marked?.removeAttribute("aria-current");
    marked = links[active];
    marked?.setAttribute("aria-current", "location");
  }
  document.addEventListener("scroll", markSection, { passive: true });
  window.addEventListener("resize", markSection);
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
