# Logsy user guide

The guide is a set of HTML pages: open [index.html](index.html) in a browser. Logsy opens it from Help ▸ User guide… (F1), from the `user-guide` folder beside `logsy.exe`.

Each page is one task, with numbered steps and screenshots of the window taken with the sample logs in [samples](samples). The pictures are in [images](images), cropped to the controls a step uses, with the rest dimmed and each control ringed and numbered in the picture itself, as the step that uses it. When the window changes, take them again from the sample logs. The [technical reference](../how-it-works/index.html) ships alongside this folder. Both sections share `guide.css` and the page order in `nav.js`. Give each second-level heading a unique ID for the section links. `crates/logsy-app/tests/guide_links.rs` checks that every link and picture names a file of the guide and that every page is listed, and `guide_examples.rs` runs the tables marked `data-examples` through Logsy's code.
