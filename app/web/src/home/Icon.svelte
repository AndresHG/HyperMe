<script lang="ts">
  // Home's icons, drawn inline (no icon font, no request), 16 by 16 on a 1.4 stroke unless sized.
  // The GitHub and Linear marks are their owners' own, filled in one colour and unaltered (#1167;
  // paths from Simple Icons, CC0, NOTICE.md), drawn 12 points wide on the 16-point grid, as the mail icon (design pass on PR 1169).
  let { name, size = 16, stroke = 1.4 }: { name: string; size?: number; stroke?: number } = $props();
</script>

<svg aria-hidden="true" width={size} height={size} viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width={stroke}>
  {#if name === 'home'}<path d="M2.5 7 8 2.5 13.5 7v6.5h-11z" />
  {:else if name === 'chat'}<path d="M2.5 3.5h11v7.5H7l-3 2.5v-2.5H2.5z" />
  {:else if name === 'commands'}<path d="M3 4.5 6 8l-3 3.5M8 12h5" />
  {:else if name === 'history'}<circle cx="8" cy="8" r="6" /><path d="M8 4.8V8l2.2 1.6" />
  {:else if name === 'dictionary'}<path d="M3 2.5h8.5a1.5 1.5 0 0 1 1.5 1.5v9.5H4.5A1.5 1.5 0 0 1 3 12z" /><path
      d="M3 12a1.5 1.5 0 0 1 1.5-1.5H13"
    />
  {:else if name === 'insights'}<path d="M3 13.5V9M6.5 13.5V5M10 13.5V7.5M13.5 13.5V2.5" stroke-linecap="round" />
  {:else if name === 'calendar'}<rect x="2.5" y="3.5" width="11" height="10" rx="1.5" /><path d="M2.5 6.5h11M5.5 2v3M10.5 2v3" />
  {:else if name === 'meetings'}<circle cx="6" cy="5.5" r="2.3" /><path d="M1.8 13a4.2 4.2 0 0 1 8.4 0M10.5 3.4a2.2 2.2 0 0 1 0 4.2M12 9.4a4.2 4.2 0 0 1 2.2 3.6" />
  {:else if name === 'knowledge'}<circle cx="4" cy="4.5" r="1.8" /><circle cx="12" cy="5.5" r="1.8" /><circle cx="7" cy="12" r="1.8" /><path d="m5.7 4.8 4.5.5M4.7 6.2l1.7 4.1M11 7.1l-2.9 3.5" />
  {:else if name === 'settings'}<circle cx="8" cy="8" r="2.2" /><path
      d="M8 1.8v2M8 12.2v2M1.8 8h2M12.2 8h2M3.6 3.6l1.4 1.4M11 11l1.4 1.4M3.6 12.4 5 11M11 5l1.4-1.4"
    />
  {:else if name === 'help'}<circle cx="8" cy="8" r="6" /><path d="M6.3 6.2a1.8 1.8 0 1 1 2.4 1.7c-.5.2-.7.6-.7 1.1M8 11.2v.1" />
  {:else if name === 'report'}<path d="M3.5 14V2.5M3.5 3h8l-1.5 3 1.5 3h-8" />
  {:else if name === 'search'}<circle cx="7" cy="7" r="4.5" /><path d="m10.5 10.5 3 3" />
  {:else if name === 'copy'}<rect x="5" y="5" width="8.5" height="8.5" rx="1.5" /><path
      d="M11 5V3.5A1 1 0 0 0 10 2.5H3.5a1 1 0 0 0-1 1V10a1 1 0 0 0 1 1H5"
    />
  {:else if name === 'paste'}<path d="M13 3.5v5.5a2 2 0 0 1-2 2H3.5M6 8 3.5 11 6 14" />
  {:else if name === 'more'}<circle cx="3.5" cy="8" r=".6" /><circle cx="8" cy="8" r=".6" /><circle cx="12.5" cy="8" r=".6" />
  {:else if name === 'play'}<path d="M5 3.2v9.6L12.8 8z" fill="currentColor" stroke-linejoin="round" />
  {:else if name === 'pause'}<path d="M5.5 3.5v9M10.5 3.5v9" stroke-width="2" stroke-linecap="round" />
  {:else if name === 'pencil'}<path d="M10.5 2.5l3 3-8 8H2.5v-3z" />
  {:else if name === 'trash'}<path d="M2.5 4.5h11M6 4.5V3h4v1.5M4 4.5l.7 9h6.6l.7-9" />
  {:else if name === 'chevron'}<path d="m4.5 6.5 3.5 3.5 3.5-3.5" stroke-linecap="round" stroke-linejoin="round" />
  {:else if name === 'send'}<path d="M8 13V3.5M4 7.5l4-4 4 4" stroke-linecap="round" stroke-linejoin="round" />
  {:else if name === 'compose'}<path d="M13 8.5v4a1 1 0 0 1-1 1H3.5a1 1 0 0 1-1-1V4a1 1 0 0 1 1-1h4" /><path d="m7 9 .4-1.9 5-5a1 1 0 0 1 1.5 1.5l-5 5z" />
  <!-- Where a task came from (#1029, frame C on #1048). -->
  {:else if name === 'person'}<circle cx="8" cy="5.5" r="2.5" /><path d="M3 13.5a5 5 0 0 1 10 0" />
  {:else if name === 'mail'}<rect x="2" y="3.5" width="12" height="9" rx="1.5" /><path d="m2.5 4.5 5.5 4 5.5-4" />
  {:else if name === 'github'}<path
      transform="translate(2 2) scale(0.5)"
      fill="currentColor"
      stroke="none"
      d="M12 .297c-6.63 0-12 5.373-12 12 0 5.303 3.438 9.8 8.205 11.385.6.113.82-.258.82-.577 0-.285-.01-1.04-.015-2.04-3.338.724-4.042-1.61-4.042-1.61C4.422 18.07 3.633 17.7 3.633 17.7c-1.087-.744.084-.729.084-.729 1.205.084 1.838 1.236 1.838 1.236 1.07 1.835 2.809 1.305 3.495.998.108-.776.417-1.305.76-1.605-2.665-.3-5.466-1.332-5.466-5.93 0-1.31.465-2.38 1.235-3.22-.135-.303-.54-1.523.105-3.176 0 0 1.005-.322 3.3 1.23.96-.267 1.98-.399 3-.405 1.02.006 2.04.138 3 .405 2.28-1.552 3.285-1.23 3.285-1.23.645 1.653.24 2.873.12 3.176.765.84 1.23 1.91 1.23 3.22 0 4.61-2.805 5.625-5.475 5.92.42.36.81 1.096.81 2.22 0 1.606-.015 2.896-.015 3.286 0 .315.21.69.825.57C20.565 22.092 24 17.592 24 12.297c0-6.627-5.373-12-12-12"
    />
  {:else if name === 'linear'}<path
      transform="translate(2 2) scale(0.5)"
      fill="currentColor"
      stroke="none"
      d="M2.886 4.18A11.982 11.982 0 0 1 11.99 0C18.624 0 24 5.376 24 12.009c0 3.64-1.62 6.903-4.18 9.105L2.887 4.18ZM1.817 5.626l16.556 16.556c-.524.33-1.075.62-1.65.866L.951 7.277c.247-.575.537-1.126.866-1.65ZM.322 9.163l14.515 14.515c-.71.172-1.443.282-2.195.322L0 11.358a12 12 0 0 1 .322-2.195Zm-.17 4.862 9.823 9.824a12.02 12.02 0 0 1-9.824-9.824Z"
    />
  {:else if name === 'source'}<circle cx="8" cy="8" r="3" />
  {/if}
</svg>
