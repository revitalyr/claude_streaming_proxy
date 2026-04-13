class MermaidHeightAdjuster {
    constructor() {
        this.scales = new Map(); // Store scale for each diagram
        this.minScale = 0.5;
        this.maxScale = 2.0;
        this.step = 0.1;
    }

    setupTabSwitching() {
        const tabs = document.querySelectorAll('.nav-tab');
        tabs.forEach(tab => {
            tab.addEventListener('click', () => {
                const targetId = tab.getAttribute('data-target');
                
                // Update UI
                document.querySelectorAll('.nav-tab').forEach(t => t.classList.remove('active'));
                document.querySelectorAll('.tab-content').forEach(c => c.classList.remove('active'));
                
                tab.classList.add('active');
                const targetContent = document.getElementById(targetId);
                targetContent.classList.add('active');

                // Re-render Mermaid if not already rendered or for visibility
                const container = targetContent.querySelector('.diagram-container');
                if (container) {
                    setTimeout(() => {
                        mermaid.run({ nodes: [container.querySelector('.mermaid')] });
                        this.adjustDiagram(container);
                    }, 100);
                }
            });
        });
    }

    setupScaleControls() {
        document.addEventListener('click', (e) => {
            const deltaBtn = e.target.closest('[data-scale-delta]');
            const resetBtn = e.target.closest('[data-reset-scale]');
            
            if (deltaBtn) {
                const container = deltaBtn.closest('.diagram-container');
                const delta = parseFloat(deltaBtn.getAttribute('data-scale-delta'));
                this.changeScale(container, delta);
            } else if (resetBtn) {
                const container = resetBtn.closest('.diagram-container');
                this.resetScale(container);
            }
        });
    }

    changeScale(container, delta) {
        const id = container.id;
        let currentScale = this.scales.get(id) || 1.0;
        currentScale = Math.min(this.maxScale, Math.max(this.minScale, currentScale + delta));
        this.scales.set(id, currentScale);
        this.applyScale(container, currentScale);
    }

    resetScale(container) {
        const id = container.id;
        this.scales.set(id, 1.0);
        this.applyScale(container, 1.0);
    }

    applyScale(container, scale) {
        const svg = container.querySelector('svg');
        if (svg) {
            svg.style.transform = `scale(${scale})`;
            svg.style.transformOrigin = 'top left';
            this.updateScaleDisplay(container, scale);
        }
    }

    updateScaleDisplay(container, scale) {
        const counter = container.querySelector('.scale-counter');
        if (counter) {
            counter.textContent = `${Math.round(scale * 100)}%`;
        }
    }

    adjustDiagram(container) {
        // Reset to 100% on fresh render
        this.resetScale(container);
    }
}