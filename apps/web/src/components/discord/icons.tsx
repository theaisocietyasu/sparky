type IconProps = { className?: string };

/** The thread glyph Discord puts beside a thread name. */
export const ThreadIcon = ({ className = "h-5 w-5" }: IconProps) => (
  <svg aria-hidden viewBox="0 0 24 24" className={className} fill="none" stroke="currentColor" strokeWidth="2" strokeLinecap="round" strokeLinejoin="round">
    <path d="M4 5.5A2.5 2.5 0 0 1 6.5 3h11A2.5 2.5 0 0 1 20 5.5v8a2.5 2.5 0 0 1-2.5 2.5H11l-4.5 4v-4h0A2.5 2.5 0 0 1 4 13.5v-8Z" />
    <path d="M8.5 8h7M8.5 11.5h4.5" />
  </svg>
);

/** The hash glyph of a text channel. */
export const HashIcon = ({ className = "h-5 w-5" }: IconProps) => (
  <svg aria-hidden viewBox="0 0 24 24" className={className} fill="currentColor">
    <path
      fillRule="evenodd"
      d="M10.99 3.16A1 1 0 1 0 9 2.84L8.15 8H4a1 1 0 0 0 0 2h3.82l-.67 4H3a1 1 0 1 0 0 2h3.82l-.8 4.84a1 1 0 0 0 1.97.32L8.85 16h4.97l-.8 4.84a1 1 0 0 0 1.97.32l.86-5.16H20a1 1 0 1 0 0-2h-3.82l.67-4H21a1 1 0 1 0 0-2h-3.82l.8-4.84a1 1 0 1 0-1.97-.32L15.15 8h-4.97l.8-4.84ZM14.15 14l.67-4H9.85l-.67 4h4.97Z"
    />
  </svg>
);

/** Discord's own mark, on the direct messages button of the server rail. */
export const DiscordIcon = ({ className = "h-7 w-7" }: IconProps) => (
  <svg aria-hidden viewBox="0 0 24 24" className={className} fill="currentColor">
    <path d="M19.73 4.87a18.2 18.2 0 0 0-4.6-1.44c-.2.36-.43.85-.59 1.23a16.9 16.9 0 0 0-5.08 0c-.16-.38-.4-.87-.6-1.23-1.6.27-3.14.75-4.6 1.44A19.08 19.08 0 0 0 .96 17.7a18.43 18.43 0 0 0 5.63 2.87c.46-.62.86-1.28 1.2-1.98-.66-.25-1.29-.55-1.88-.9.16-.12.31-.24.46-.36a13.1 13.1 0 0 0 11.26 0l.46.36c-.6.35-1.23.65-1.88.9.35.7.75 1.36 1.2 1.98 2.03-.63 3.94-1.6 5.64-2.87a19 19 0 0 0-3.32-12.83ZM8.3 15.12c-1.1 0-2-1.02-2-2.27 0-1.24.88-2.26 2-2.26s2.02 1.02 2 2.26c0 1.25-.89 2.27-2 2.27Zm7.4 0c-1.1 0-2-1.02-2-2.27 0-1.24.88-2.26 2-2.26s2.02 1.02 2 2.26c0 1.25-.88 2.27-2 2.27Z" />
  </svg>
);

/** The open in new tab glyph on link buttons. */
export const ExternalIcon = ({ className = "h-4 w-4" }: IconProps) => (
  <svg aria-hidden viewBox="0 0 24 24" className={className} fill="currentColor">
    <path d="M15 2a1 1 0 0 1 1-1h6a1 1 0 0 1 1 1v6a1 1 0 1 1-2 0V4.41l-4.3 4.3a1 1 0 1 1-1.4-1.42L19.58 3H16a1 1 0 0 1-1-1Z" />
    <path d="M5 2a3 3 0 0 0-3 3v14a3 3 0 0 0 3 3h14a3 3 0 0 0 3-3v-6a1 1 0 1 0-2 0v6a1 1 0 0 1-1 1H5a1 1 0 0 1-1-1V5a1 1 0 0 1 1-1h6a1 1 0 1 0 0-2H5Z" />
  </svg>
);
