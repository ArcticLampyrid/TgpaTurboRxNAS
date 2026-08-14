## Spec Mainteinance Criteria
1. All features currently implemented should be described in `/spec/*`. 
2. Divide the spec into many small files if it is too long. Use bidirectional links to connect them.
3. The ideal spec are one that accurately reflects the current state of the module, is easy to read, and serves as a reliable reference for reproducing the behavior.
2. When working, please keep spec up-to-date. I.e., if you add a new feature, please update the spec accordingly. If you remove a feature, please remove it from the spec.
3. When editing spec, please make your changes integrated in the original text, rather than appending new text at the end. You should keep it as it exists on the beginning of this document.
4. Keep the document clean and easy to read, but do not hesitate to add necessary details to clarify the design. Record all important bussines logic in spec.
5. Make less but more accurate changes. Avoid making trivial changes that do not add value.

## Programming Style
- Prefer to use functional style over object-oriented style when possible.
- Pay attention to data flow and state management. Prefer immutable data structures when possible.
- Follow SSOT (Single Source of Truth) principle. Avoid duplicating data and logic across the codebase.
- Write modular code. Break down large functions into smaller, reusable functions. But avoid creating too many small functions that make the code hard to follow.
- Keep related data and functions together. Prefer to use AoS (Array of Structures) over SoA (Structure of Arrays) when it improves code clarity.
- Keep performance in mind, but do not sacrifice code readability for minor performance gains.
