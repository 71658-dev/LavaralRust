// Admin-only behaviour. Loaded through vite() so it carries the CSP nonce; no inline handlers are used.

document.addEventListener('submit', (event) => {
    const form = event.target;
    const message = form.dataset.confirm;

    if (message && !window.confirm(message)) {
        event.preventDefault();
    }
});

const editor = document.querySelector('[data-field-editor]');

if (editor) {
    const list = editor.querySelector('[data-field-rows]');
    const template = editor.querySelector('#field-row-template');

    const renumber = () => {
        list.querySelectorAll('[data-field-row]').forEach((row, index) => {
            row.querySelectorAll('[name^="fields["]').forEach((input) => {
                input.name = input.name.replace(/^fields\[\d+\]/, `fields[${index}]`);
            });
            row.querySelectorAll('[data-row-number]').forEach((el) => {
                el.textContent = String(index + 1);
            });
        });
    };

    const syncKindOptions = (row) => {
        const kind = row.querySelector('[data-kind]')?.value;
        row.querySelectorAll('[data-show-for]').forEach((el) => {
            el.hidden = !el.dataset.showFor.split(' ').includes(kind);
        });
    };

    editor.addEventListener('click', (event) => {
        const button = event.target.closest('button[data-action]');
        if (!button) return;

        const row = button.closest('[data-field-row]');
        const action = button.dataset.action;

        if (action === 'add') {
            const fragment = template.content.cloneNode(true);
            list.appendChild(fragment);
            const added = list.lastElementChild;
            syncKindOptions(added);
            added.querySelector('input')?.focus();
        } else if (action === 'remove' && row) {
            row.remove();
        } else if (action === 'up' && row?.previousElementSibling) {
            row.parentNode.insertBefore(row, row.previousElementSibling);
        } else if (action === 'down' && row?.nextElementSibling) {
            row.parentNode.insertBefore(row.nextElementSibling, row);
        }

        renumber();
    });

    editor.addEventListener('change', (event) => {
        if (event.target.matches('[data-kind]')) {
            syncKindOptions(event.target.closest('[data-field-row]'));
        }
    });

    list.querySelectorAll('[data-field-row]').forEach(syncKindOptions);
    editor.closest('form').addEventListener('submit', renumber);
    renumber();
}
