// Enhance the static reference without fetching data, including under file://.
"use strict";

function showCheckpoints(seek) {
  const slider = seek.querySelector("input");
  const interval = Number(slider.list.options[1].value) - 1;
  function update() {
    // Checkpoint k starts at line k * interval + 1 (logsy-index).
    const line = slider.valueAsNumber;
    const scanned = (line - 1) % interval;
    const format = value => value.toLocaleString("en-US");
    seek.querySelector("output").value = format(line);
    seek.querySelector("#checkpoint").textContent = format(line - scanned);
    seek.querySelector("#scan").textContent = format(scanned);
    slider.setAttribute("aria-valuetext", "Line " + format(line) + ", scan " + format(scanned) + " lines");
  }
  slider.addEventListener("input", update);
  seek.hidden = false;
  update();
}

function inspectCaptures(example) {
  const rules = document.querySelector("#shop-profile pre").textContent.split("\n");
  const parts = example.querySelectorAll("[data-capture]");
  const values = example.querySelectorAll(".cap");
  const display = example.querySelector(".capture-rule");
  const choices = [];
  for (const [index, part] of parts.entries()) {
    const title = part.querySelector("strong");
    const button = document.createElement("button");
    button.textContent = title.textContent;
    title.replaceWith(button);
    choices.push(button);
    button.addEventListener("click", () => {
      const name = part.dataset.capture;
      const rule = rules.find(line => line.startsWith("pattern = ") && line.includes("(?<" + name + ">"));
      display.querySelector("code").textContent = rule;
      choices.forEach((choice, position) => {
        choice.setAttribute("aria-pressed", position === index);
        values[position].classList.toggle("selected", position === index);
      });
    });
  }
  display.hidden = false;
  choices[0].click();
}

function filterDefinitions(search) {
  const field = search.querySelector("input");
  const count = search.querySelector("output");
  const clear = search.querySelector("button");
  const sections = Array.from(document.querySelectorAll(".definitions"), section => ({
    section,
    entries: Array.from(section.querySelectorAll("tbody tr"), row => ({
      row, text: Array.from(row.cells, cell => cell.textContent).join(" ").toLowerCase()
    }))
  }));

  function update() {
    const words = field.value.toLowerCase().trim().split(/\s+/);
    let total = 0;
    for (const {section, entries} of sections) {
      let matches = 0;
      for (const {row, text} of entries) {
        row.hidden = !words.every(word => text.includes(word));
        if (!row.hidden) matches++;
      }
      section.hidden = !matches;
      total += matches;
    }
    count.value = total === 0 ? "No matches" : total === 1 ? "1 term" : total + " terms";
    clear.disabled = !field.value;
  }
  function reset() {
    field.value = "";
    update();
  }
  clear.addEventListener("click", () => { reset(); field.focus(); });
  field.addEventListener("input", update);
  // A section link should work even when its destination has been filtered out.
  document.querySelector(".toc").addEventListener("click", reset);
  window.addEventListener("hashchange", () => {
    if (!field.value) return;
    reset();
    document.querySelector(":target")?.scrollIntoView();
  });
  search.hidden = false;
  update();
}

function filterTargets(table) {
  const rows = Array.from(table.tBodies[0].rows);
  const filters = document.createElement("div");
  filters.className = "target-filters";
  filters.setAttribute("role", "group");
  filters.setAttribute("aria-label", "Filter benchmark targets");
  for (const [label, status] of [["All", ""], ["Met", "met"], ["Not met", "missed"], ["Incomplete", "open"]]) {
    const matches = rows.filter(row => !status || row.querySelector(".status." + status));
    const button = document.createElement("button");
    button.textContent = label + " (" + matches.length + ")";
    button.setAttribute("aria-pressed", !status);
    button.addEventListener("click", () => {
      for (const row of rows) row.hidden = !matches.includes(row);
      for (const item of filters.children) item.setAttribute("aria-pressed", item === button);
    });
    filters.append(button);
  }
  table.before(filters);
}

function formatExample(code) {
  // Preserve the original whitespace and backslashes when copying TOML.
  const source = code.textContent;
  const button = document.createElement("button");
  button.className = "copy-example";
  button.textContent = "Copy TOML";
  button.addEventListener("click", async () => {
    try {
      await navigator.clipboard.writeText(source);
      button.textContent = "Copied";
    } catch {
      const range = document.createRange();
      range.selectNodeContents(code);
      const selection = window.getSelection();
      selection.removeAllRanges();
      selection.addRange(range);
      button.textContent = "Selected · press Ctrl+C";
    }
    setTimeout(() => { button.textContent = "Copy TOML"; }, 2500);
  });
  code.closest(".snippet, details").querySelector("h3, summary").after(button);
  code.replaceChildren();
  for (const line of source.split(/(\n)/)) {
    const equals = line.indexOf(" = ");
    if (equals !== -1) {
      const key = document.createElement("span");
      key.textContent = line.slice(0, equals);
      const value = document.createElement("span");
      value.textContent = line.slice(equals + 3);
      code.append(key, " = ", value);
    } else if (line.startsWith("[")) {
      const section = document.createElement("b");
      section.textContent = line;
      code.append(section);
    } else {
      code.append(line);
    }
  }
}

document.querySelectorAll(".seek").forEach(showCheckpoints);
document.querySelectorAll(".annotated").forEach(inspectCaptures);
document.querySelectorAll(".term-search").forEach(filterDefinitions);
document.querySelectorAll(".targets").forEach(filterTargets);
document.querySelectorAll(".snippet pre code, #shop-profile pre code").forEach(formatExample);
