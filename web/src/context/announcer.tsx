/*
 * Copyright (c) [2026] SUSE LLC
 *
 * All Rights Reserved.
 *
 * This program is free software; you can redistribute it and/or modify it
 * under the terms of the GNU General Public License as published by the Free
 * Software Foundation; either version 2 of the License, or (at your option)
 * any later version.
 *
 * This program is distributed in the hope that it will be useful, but WITHOUT
 * ANY WARRANTY; without even the implied warranty of MERCHANTABILITY or
 * FITNESS FOR A PARTICULAR PURPOSE.  See the GNU General Public License for
 * more details.
 *
 * You should have received a copy of the GNU General Public License along
 * with this program; if not, contact SUSE LLC.
 *
 * To contact SUSE LLC about this file by physical or electronic mail, you may
 * find current contact information at www.suse.com.
 */

import React, { createContext, useCallback, useContext, useEffect, useRef, useState } from "react";
import { createPortal } from "react-dom";
import a11yStyles from "@patternfly/react-styles/css/utilities/Accessibility/accessibility";
import { last } from "radashi";
import type { TranslatedString } from "~/i18n";

/**
 * How urgent a message is.
 *
 * - "polite" waits until the screen reader finishes what it is saying. Right
 *   for almost everything.
 * - "assertive" interrupts it. Only for what the user cannot miss, like losing
 *   data.
 *
 * @see https://developer.mozilla.org/en-US/docs/Web/Accessibility/ARIA/Reference/Attributes/aria-live
 */
type Politeness = "polite" | "assertive";

type AnnounceOptions = {
  /** "polite" by default. */
  politeness?: Politeness;
};

/**
 * What to say: a translated text, or a React element to reuse a sentence that
 * has markup. An empty string clears the last message. Untranslated texts are
 * rejected on purpose.
 */
type Message = TranslatedString | "" | React.ReactElement;

/** Says a message to screen reader users. */
type Announce = (message: Message, options?: AnnounceOptions) => void;

const AnnouncerContext = createContext<Announce | undefined>(undefined);

/** Moves the live regions into an element. Returns a function to undo it. */
type RegisterTarget = (element: HTMLElement) => () => void;

const AnnouncerTargetContext = createContext<RegisterTarget | undefined>(undefined);

/** The current message, and which of the two nodes has it. */
type Slot = {
  active: 0 | 1;
  message: Message;
};

const emptySlot: Slot = { active: 0, message: "" };

/** The current message of each politeness level. */
type Slots = Record<Politeness, Slot>;

const emptySlots: Slots = { polite: emptySlot, assertive: emptySlot };

/** Puts the next message in the other node. */
const nextSlot = ({ active }: Slot, message: Message): Slot => ({
  active: active === 0 ? 1 : 0,
  message,
});

/**
 * Where the messages of one politeness level are written.
 *
 * Its two nodes take turns, so that the same message sent twice in a row is
 * read twice.
 *
 * They have no `role="status"` or `role="alert"` on purpose: screen readers
 * would list them next to the real ones of the page.
 *
 * @see https://www.sarasoueidan.com/blog/accessible-notifications-with-aria-live-regions-part-2/
 */
function LiveRegion({ politeness, slot }: { politeness: Politeness; slot: Slot }) {
  const messageFor = (index: Slot["active"]) => (slot.active === index ? slot.message : "");

  return (
    <>
      <div aria-live={politeness} aria-atomic="true">
        {messageFor(0)}
      </div>
      <div aria-live={politeness} aria-atomic="true">
        {messageFor(1)}
      </div>
    </>
  );
}

/**
 * Lets the components inside it talk to screen reader users, through
 * {@link useAnnounce}. Mount it once, near the root of the application.
 *
 * Messages are written in live regions: elements that nobody sees, and that
 * screen readers read when their text changes. For that to work, the regions
 * must be on the page, empty, before the first message. Never hide them with
 * `display: none`, or screen readers will not know about them.
 *
 * There is no queue: a new message replaces the previous one. Messages are
 * written a moment after they are sent, so tests may have to wait for them.
 *
 * @see https://inclusive-components.design/notifications/#live-regions
 */
function AnnouncerProvider({ children }: React.PropsWithChildren) {
  const [slots, setSlots] = useState<Slots>(emptySlots);
  const [targets, setTargets] = useState<HTMLElement[]>([]);

  // Messages sent but not written yet.
  const pending = useRef<Partial<Record<Politeness, ReturnType<typeof setTimeout>>>>({});

  const dropPending = useCallback(() => {
    Object.values(pending.current).forEach(clearTimeout);
    pending.current = {};
  }, []);

  useEffect(() => dropPending, [dropPending]);

  // Memoized, so that a message does not render again everything that uses it.
  const announce = useCallback<Announce>((message, options = {}) => {
    const { politeness = "polite" } = options;
    // Not written right now because the focus may be about to move, for example
    // when leaving a field, and Orca drops what it has not said yet when it does.
    clearTimeout(pending.current[politeness]);
    pending.current[politeness] = setTimeout(() => {
      setSlots((current) => ({ ...current, [politeness]: nextSlot(current[politeness], message) }));
    });
  }, []);

  // When the regions move, messages not read yet are dropped: for the browser a
  // region that has just moved is a new one, and its text may not be read.
  //
  // Memoized, or AnnouncerTarget would register itself again and again.
  const registerTarget = useCallback<RegisterTarget>(
    (element) => {
      dropPending();
      setTargets((current) => [...current, element]);
      setSlots(emptySlots);

      return () => {
        dropPending();
        setTargets((current) => current.filter((target) => target !== element));
        setSlots(emptySlots);
      };
    },
    [dropPending],
  );

  const target = last(targets) ?? document.body;

  return (
    <AnnouncerContext.Provider value={announce}>
      <AnnouncerTargetContext.Provider value={registerTarget}>
        {children}
        {/* In a portal, so that the styles of the page do not affect the regions. */}
        {createPortal(
          <div className={a11yStyles.screenReader}>
            <LiveRegion politeness="polite" slot={slots.polite} />
            <LiveRegion politeness="assertive" slot={slots.assertive} />
          </div>,
          target,
        )}
      </AnnouncerTargetContext.Provider>
    </AnnouncerContext.Provider>
  );
}

/**
 * Keeps announcements working inside a modal dialog. `Popup` already has it;
 * any other modal dialog has to mount its own.
 *
 * While a modal dialog is open, screen readers ignore the rest of the page,
 * live regions included. So the regions move into the dialog, and go back when
 * it closes:
 *
 * ```
 * No dialog open:            Dialog open:
 *
 * document.body              document.body
 * +-- #app                   +-- #app (ignored)
 * +-- live regions           +-- dialog
 *                                +-- live regions
 * ```
 *
 * If there are several, the last one mounted gets the regions. Without an
 * {@link AnnouncerProvider} it does nothing.
 */
function AnnouncerTarget() {
  const registerTarget = useContext(AnnouncerTargetContext);
  const [element, setElement] = useState<HTMLElement | null>(null);

  useEffect(() => {
    if (registerTarget && element) return registerTarget(element);
  }, [registerTarget, element]);

  if (!registerTarget) return null;

  return <div ref={setElement} />;
}

/**
 * Returns a function to tell something to screen reader users.
 *
 * Use it for changes that can be seen but do not move the focus, like an entry
 * added to a list or a new number of results.
 *
 * Do not use it just when a dialog opens or closes: the message can get lost.
 *
 * @example
 * const announce = useAnnounce();
 * // TRANSLATORS: screen reader announcement when an entry is removed. %s is the entry value.
 * announce(sprintf(_("%s removed."), label));
 *
 * @throws when there is no {@link AnnouncerProvider} above.
 */
function useAnnounce(): Announce {
  const announce = useContext(AnnouncerContext);

  if (!announce) {
    throw new Error("useAnnounce needs an AnnouncerProvider ancestor");
  }

  return announce;
}

export { AnnouncerProvider, AnnouncerTarget, useAnnounce };
export type { AnnounceOptions };
