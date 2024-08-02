import { useState, useEffect, useCallback } from 'react';

export interface Position {
  top: number;
  bottom: number;
  scrollY: number;
  scrollX: number;
  height: number;
  width: number;
}

export const useElementPosition = (elementId: string, delay = 0): Position => {
  const [position, setPosition] = useState<Position>({
    bottom: 0,
    height: 0,
    scrollX: 0,
    scrollY: 0,
    top: 0,
    width: 0,
  });

  const updatePosition = useCallback(() => {
    const element = document.getElementById(elementId);
    if (element) {
      setTimeout(() => {
        const rect = element.getBoundingClientRect();
        setPosition({
          bottom: rect.bottom,
          height: rect.height,
          scrollX: window.scrollX,
          scrollY: window.scrollY,
          top: rect.top,
          width: rect.width,
        });
      }, delay); // Small delay to allow layout updates
    }
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [elementId]);

  useEffect(() => {
    updatePosition();

    window.addEventListener('scroll', updatePosition);
    window.addEventListener('resize', updatePosition);
    window.addEventListener('orientationchange', updatePosition);

    const observer = new MutationObserver(updatePosition);
    const element = document.getElementById(elementId);
    if (element) {
      observer.observe(element, { attributes: true, childList: true, subtree: true });
    }

    return () => {
      window.removeEventListener('scroll', updatePosition);
      window.removeEventListener('resize', updatePosition);
      window.removeEventListener('orientationchange', updatePosition);
      observer.disconnect();
    };
  }, [elementId, updatePosition]);

  return position;
};

export default useElementPosition;
