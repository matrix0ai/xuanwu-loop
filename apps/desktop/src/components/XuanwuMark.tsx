/** RFC 0019: the eaves-tile roundel, a snake coiled round a tortoise scute. */
export function XuanwuMark({ size = 22 }: { size?: number }) {
  return (
    <svg className="xuanwu-mark" width={size} height={size} viewBox="0 0 32 32" aria-hidden="true" fill="none">
      <circle cx="16" cy="16" r="14.5" stroke="currentColor" strokeWidth="1.5" />
      <path d="M16 10.5l4.8 2.75v5.5L16 21.5l-4.8-2.75v-5.5z" stroke="currentColor" strokeWidth="1.5" strokeLinejoin="round" />
      <path
        d="M8.2 21.5C5.500 16 7 9.5 12.5 7.200c5-2 10.500 .3 12 5.300 1.500 5.200-1.200 11-6.500 12.300-3.500 .8-6.500-.3-7-2.300"
        stroke="var(--accent-primary)"
        strokeWidth="2"
        strokeLinecap="round"
      />
      <circle cx="11" cy="22.2" r="1.8" fill="var(--accent-primary)" />
    </svg>
  );
}
