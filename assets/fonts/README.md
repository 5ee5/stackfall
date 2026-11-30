# Fonts

`texgyreheroscn-bold.otf` and `texgyreheroscn-regular.otf` are TeX Gyre Heros
Condensed Bold and Regular, version 2.004 by Bogusław Jackowski and Janusz M. Nowacki,
unmodified. TeX Gyre Heros is URW's Nimbus Sans, which URW released under the GUST
Font License for the TeX Gyre project. That makes Heros Condensed the same design as
the Nimbus Sans Narrow that docs/DESIGN.md calls for.

The fonts are under the **GUST Font License** (`GUST-FONT-LICENSE.txt`). It's an
instance of the LaTeX Project Public License 1.3c (`LPPL-1.3c.txt`), which allows
bundling the fonts with software, inside the binary as here.

Stackfall ships only these two OpenType files from the TeX Gyre Heros package. The
other styles and the Type 1 files are left out, and no file is changed. The complete
package is at <https://ctan.org/pkg/tex-gyre-heros>.
`README-TeX-Gyre-Heros.txt` and `MANIFEST-TeX-Gyre-Heros.txt` are the package's own
notices.

Nimbus Sans Narrow itself isn't bundled. URW's current release of it is under the
AGPL with an exception that only covers fonts embedded in PostScript or PDF
documents, so building it into a program isn't covered.
