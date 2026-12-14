# Fandom covers

Stories without a cover image get a generated one. When a story's first fandom has a folder
here, its cover uses that fandom's color and one of its drawings. Which drawing it gets depends
on the title, so every story always gets the same cover. Other fandoms get a color from their
name and one of the patterns in `_default/`.

Both apps (desktop and Android) read this folder. You don't need to change any code to add or
change a cover: add files here and rebuild.

## Add your fandom

1. Make a folder named after the fandom, in lower case with dashes: `covers/my-fandom/`.
2. Add a `fandom.json`:

   ```json
   {
     "name": "My Fandom",
     "match": ["my fandom", "another name for it"],
     "hue": 210
   }
   ```

   - `match`: lower-case pieces of AO3's fandom tag. If any one of them appears in the story's
     first fandom, the story gets this folder's covers. For example, `"boku no hero"` matches
     `僕のヒーローアカデミア | Boku no Hero Academia | My Hero Academia`.
   - `hue`: the cover color on the color wheel, 0 to 359: 0 red, 30 orange, 50 yellow,
     120 green, 190 cyan, 220 blue, 270 purple, 320 pink.
3. Add one or more drawings as `.svg` files (any names). More drawings means more variety on a
   shelf.
4. Run `cargo test -p fander-core covers`. It checks every file here.

## How to draw one

- The canvas is `viewBox="0 0 170 221"`: the part of the cover above the author's name.
- Draw everything in black (`fill="#000"` or `stroke="#000"`). The app tints it in the
  fandom's color and shows it faintly behind the title, so keep shapes big and simple.
- `opacity` works for lighter parts. Leave the bottom-left corner fairly clear, because the
  title sits there.
- Use plain shapes only: `path`, `circle`, `ellipse`, `rect`, `line`, `polygon`, `polyline`,
  `g` with `transform`, and `fill-rule="evenodd"` for holes. Don't use text, images, filters,
  masks or gradients.
- Draw your own symbols. Don't copy official logos or artwork.

Start from a drawing in an existing folder, for example `naruto/kunai-and-shuriken.svg`.
