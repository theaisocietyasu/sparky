import { type RefObject, useEffect } from "react";

// a menu that is open should close when you click next to it or press escape. the menu and the
// threads sheet both need that, so its written once.
/**
 * Closes an open panel on a press outside it or on Escape. A press on an element that matches
 * opener is left alone, because the opener toggles the panel itself.
 */
export const useDismiss = (panel: RefObject<HTMLElement | null>, isOpen: boolean, onClose: () => void, opener?: string) => {
  useEffect(() => {
    if (!isOpen) return;
    const onPress = (event: PointerEvent) => {
      const target = event.target as HTMLElement;
      if (panel.current?.contains(target)) return;
      if (opener && target.closest(opener)) return;
      onClose();
    };
    const onKey = (event: KeyboardEvent) => {
      if (event.key === "Escape") onClose();
    };
    document.addEventListener("pointerdown", onPress);
    document.addEventListener("keydown", onKey);
    return () => {
      document.removeEventListener("pointerdown", onPress);
      document.removeEventListener("keydown", onKey);
    };
  }, [panel, isOpen, onClose, opener]);
};
