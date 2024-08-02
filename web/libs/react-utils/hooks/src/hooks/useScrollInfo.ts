import React from 'react';
import { trailingThrottle } from '@zsoft/helper-functions';
import { useEventListener, UseEventListnerOptions } from './useEventListener';
import { useIsomorphicLayoutEffect } from './useIsomorphicLayoutEffect';

interface ScrollInfo {
  bottom: number;
  hasScrolled: boolean;
  percentageScrolled: number;
  top: number;
}

export const getScrollPosition = () => window.scrollY || document.documentElement.scrollTop;
export const getScrollTop = () => (document.scrollingElement || document.documentElement).scrollTop;
export const getScrollBottom = () => Math.abs(window.innerHeight + getScrollPosition() - document.body.scrollHeight);

export const getPageScrollPercentage = () => {
  const scrollPosition = getScrollPosition();
  const scrollHeight = document.documentElement.scrollHeight - document.documentElement.clientHeight;
  const scrollTop = scrollPosition / scrollHeight || 0;
  return scrollTop * 100;
};

export const useScrollInfo = (maxWait = 100, scrollEventListenerOptions?: UseEventListnerOptions): ScrollInfo => {
  const [scrollInfo, setScrollInfo] = React.useState<ScrollInfo>({
    bottom: 0,
    hasScrolled: false,
    percentageScrolled: 0,
    top: 0,
  });

  const handleScroll = () => {
    const newScrollInfo = {
      bottom: getScrollBottom(),
      hasScrolled: true,
      percentageScrolled: getPageScrollPercentage(),
      top: getScrollTop(),
    };
    setScrollInfo(newScrollInfo);
  };

  const scrollListener = trailingThrottle(handleScroll, maxWait);

  useEventListener('scroll', scrollListener, undefined, scrollEventListenerOptions);

  useIsomorphicLayoutEffect(() => {
    scrollListener();
  }, []);

  return scrollInfo;
};

export default useScrollInfo;
