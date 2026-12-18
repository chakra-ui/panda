# Selector matching

How `pandacss_stylesheet` reads a condition's selector to decide whether two rules can compete. Used by the
`condition_order_by_text` warning; CSS sorting doesn't depend on it.

## The model: boxes

The cascade compares declarations for one property on one box. A box is an element or one of its pseudo-elements. A rule
on `::before` never competes with a rule on `::after` or on the element itself, so their order can't matter.

```
&[data-z]::before, &#x::after      →  ::before  (0,2,1)   ::after (1,1,1)
&[data-a]::before                  →  ::before  (0,2,1)
                                       └─ same box, same specificity: source order decides
```

Two condition stacks only race when some box gets the same specificity from both.

## Rules from the spec

Sources: Selectors Level 4, CSS Pseudo-Elements Level 4, CSS Cascade Level 5.

- **A pseudo-element ends its compound.** Only pseudo-classes may follow it (`::before:hover`,
  `::-webkit-scrollbar-thumb:vertical`), and those describe the pseudo-element, not the element.
- **Pseudo-elements are invalid inside `:is()`, `:where()`, `:not()` and `:has()`.** What sits inside a functional
  pseudo-class never changes the box, and its commas don't split the list.
- **Chains are their own box.** `::before::marker` is allowed and is a different box from `::marker`. Chains not
  explicitly allowed (`::marker::before`) are invalid.
- **Spellings fold.** Legacy `:before`, `:after`, `:first-line` and `:first-letter` equal their `::` forms. Names are
  ASCII case-insensitive.
- **Vendor aliases are one box.** `::-webkit-input-placeholder`, `::-moz-placeholder` and `::-ms-input-placeholder` are
  `::placeholder`. `::-moz-selection` is `::selection`. `::-webkit-file-upload-button` and `::-ms-browse` are
  `::file-selector-button`. `::-webkit-backdrop` is `::backdrop`.
- **Not every look-alike is an alias.** `::-webkit-details-marker` is a separate part of `<summary>`, not `::marker`.
- **Functional pseudo-elements are open.** `::part(a)` and `::part(b)` can land on one element, and `::slotted()`
  targets real elements, so their box is unknown and treated as any box.
- **A selector list matches item by item.** A rule's specificity on a box comes from the most specific item that matches
  it, not from the list's strongest item.
- **Specificity of functional pseudo-classes.** `:is()`, `:not()` and `:has()` take their most specific argument.
  `:where()` adds nothing. `:nth-child(… of S)` adds a class plus `S`. A pseudo-element counts as a type. `&` stands for
  Panda's class.
- **`::first-letter` sits inside `::first-line`** and inherits from it. They are different boxes, so their order never
  matters.

## How Panda applies it

`selector_branches` expands a condition stack into branches: one item picked from each selector list.

- Each branch records the box it styles (`""` for the element, the pseudo-element chain otherwise, unknown for
  functional pseudo-elements), its specificity, and the item it picked from each condition.
- Two stacks tie when one branch from each styles the same box with equal specificity. An unknown box ties with any box.
- Stacks are expanded up to 64 branches. Past that, the check falls back to whole-list specificity.
- The help text comes from the tying branches. List conditions narrow to the tying item. The later condition nests
  without its pseudo-elements, since a selector can't end in two.
- The later condition can't be nested when dropping its pseudo-elements changes what it matches: a pseudo-class follows
  them (`:vertical` would move onto the element), or one takes arguments (dropping `::part(b)` drops the `b`). The help
  suggests higher specificity instead.

## Not modelled

- **States that exclude each other.** `:horizontal` and `:vertical` thumbs never match together, but states on a
  pseudo-element are treated as overlapping. That's right for `:hover` and `:focus`, which can.
- **Element-level exclusivity.** `#x` and `#y` can't match one element, but every element-level item is the same box.
- **CSS sort order.** Emission still ranks a list by its strongest item. Only the warning reads items one by one.
