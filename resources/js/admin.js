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

const uploader = document.querySelector('[data-uploader]');

if (uploader) {
    const dialog = uploader.closest('dialog');
    const dropzone = uploader.querySelector('[data-dropzone]');
    const input = uploader.querySelector('input[type="file"]');
    const list = uploader.querySelector('[data-upload-queue]');
    const status = uploader.querySelector('[data-upload-status]');
    const submit = uploader.querySelector('[data-upload-submit]');
    const text = uploader.dataset;
    const accepted = input.accept.split(',');
    const maxFiles = Number(text.maxFiles);
    const maxBytes = Number(text.maxBytes);
    const defaultLabel = submit.textContent;
    let queue = [];
    let depth = 0;

    const extensionOf = (file) => `.${file.name.split('.').pop().toLowerCase()}`;
    const kindOf = (file) => {
        const extension = extensionOf(file).slice(1);
        const families = {
            image: ['jpg', 'jpeg', 'png', 'gif', 'webp'],
            pdf: ['pdf'],
            document: ['doc', 'docx', 'odt', 'rtf', 'epub'],
            spreadsheet: ['xls', 'xlsx', 'ods'],
            presentation: ['ppt', 'pptx', 'odp'],
            archive: ['zip', '7z', 'rar', 'gz', 'tgz', 'tar'],
            audio: ['mp3', 'm4a', 'ogg', 'opus', 'wav', 'flac', 'aac'],
            video: ['mp4', 'm4v', 'webm', 'mov'],
        };
        return Object.keys(families).find((kind) => families[kind].includes(extension)) ?? 'file';
    };
    const formatSize = (bytes) =>
        bytes < 1024 * 1024 ? `${Math.ceil(bytes / 1024)} KB` : `${(bytes / 1024 / 1024).toFixed(1)} MB`;

    const preview = (file) => {
        const box = document.createElement('span');
        box.className = 'preview';
        const kind = kindOf(file);

        if (kind === 'image') {
            const image = document.createElement('img');
            image.src = URL.createObjectURL(file);
            image.alt = '';
            image.className = 'size-full object-cover';
            const release = () => URL.revokeObjectURL(image.src);
            image.addEventListener('load', release);
            image.addEventListener('error', release);
            box.append(image);
        } else {
            box.dataset.kind = kind;
            box.append(uploader.querySelector(`[data-kind-icon="${kind}"]`).content.cloneNode(true));
        }
        return box;
    };

    const render = () => {
        list.replaceChildren(
            ...queue.map((file, index) => {
                const item = document.createElement('li');
                const name = document.createElement('span');
                name.className = 'min-w-0 flex-1 truncate font-medium';
                name.textContent = file.name;
                name.title = file.name;
                const size = document.createElement('span');
                size.className = 'shrink-0 font-mono text-xs text-muted';
                size.textContent = formatSize(file.size);
                const remove = document.createElement('button');
                remove.type = 'button';
                remove.className = 'btn-icon shrink-0 text-muted hover:bg-chip hover:text-ink';
                remove.setAttribute('aria-label', text.labelRemove.replace(':name', file.name));
                remove.append(uploader.querySelector('[data-close-upload] svg').cloneNode(true));
                remove.addEventListener('click', () => {
                    queue.splice(index, 1);
                    render();
                });
                item.append(preview(file), name, size, remove);
                return item;
            }),
        );
        list.hidden = queue.length === 0;
        submit.disabled = queue.length === 0;
        submit.textContent = queue.length ? text.labelSubmit.replace(':count', String(queue.length)) : defaultLabel;
    };

    const add = (files) => {
        const notes = [];

        for (const file of files) {
            if (!accepted.includes(extensionOf(file))) {
                notes.push(text.messageUnsupported.replace(':name', file.name));
            } else if (file.size > maxBytes) {
                notes.push(text.messageTooBig.replace(':name', file.name));
            } else if (queue.length >= maxFiles) {
                notes.push(text.messageTooMany);
                break;
            } else {
                queue.push(file);
            }
        }

        status.textContent = notes.join(' ');
        render();
    };

    // Picking or dropping files lines them up with previews; the upload starts from the submit button...
    input.addEventListener('change', () => {
        add(input.files);
        input.value = '';
    });
    uploader.addEventListener('submit', (event) => {
        if (!queue.length) return event.preventDefault();

        const transfer = new DataTransfer();
        queue.forEach((file) => transfer.items.add(file));
        input.files = transfer.files;

        status.textContent = text.messageUploading.replace(':count', String(queue.length));
        uploader.toggleAttribute('data-uploading', true);
    });

    dropzone.addEventListener('dragenter', (event) => {
        event.preventDefault();
        depth += 1;
        dropzone.toggleAttribute('data-dragging', true);
    });
    dropzone.addEventListener('dragover', (event) => event.preventDefault());
    dropzone.addEventListener('dragleave', () => {
        depth -= 1;
        if (depth === 0) dropzone.toggleAttribute('data-dragging', false);
    });
    dropzone.addEventListener('drop', (event) => {
        event.preventDefault();
        depth = 0;
        dropzone.toggleAttribute('data-dragging', false);
        add(event.dataTransfer.files);
    });

    // A file dropped beside the box would otherwise make the browser leave the page to open it...
    window.addEventListener('dragover', (event) => event.preventDefault());
    window.addEventListener('drop', (event) => event.preventDefault());

    // The uploader lives in a modal: buttons open it (also for browsers without `commandfor`), dragging
    // files onto the page opens it, and it reopens to show the server's errors after a rejected upload...
    const open = () => dialog.open || dialog.showModal();

    document.querySelectorAll('[data-open-upload]').forEach((button) =>
        button.addEventListener('click', (event) => {
            event.preventDefault();
            open();
        }),
    );
    dialog.querySelectorAll('[data-close-upload]').forEach((button) =>
        button.addEventListener('click', (event) => {
            event.preventDefault();
            dialog.close();
        }),
    );
    dialog.addEventListener('click', (event) => event.target === dialog && dialog.close());
    window.addEventListener('dragenter', (event) => event.dataTransfer?.types.includes('Files') && open());

    input.required = false;
    render();
    if (dialog.hasAttribute('data-open-on-load')) open();
}

const viewToggle = document.querySelector('[data-media-views]');
const mediaLayout = document.querySelector('[data-media-layout]');

if (viewToggle && mediaLayout) {
    const buttons = viewToggle.querySelectorAll('[data-media-view]');
    const show = (view) => {
        mediaLayout.dataset.mediaLayout = view;
        buttons.forEach((button) => button.setAttribute('aria-pressed', String(button.dataset.mediaView === view)));
        localStorage.setItem('media-view', view);
    };

    viewToggle.hidden = false;
    buttons.forEach((button) => button.addEventListener('click', () => show(button.dataset.mediaView)));
    show(localStorage.getItem('media-view') === 'list' ? 'list' : 'grid');
}

const player = document.querySelector('[data-player]');

if (player) {
    const stage = player.querySelector('[data-player-stage]');
    const title = player.querySelector('[data-player-title]');
    const fallback = player.querySelector('[data-player-open]');

    const play = (link) => {
        const media = document.createElement(link.dataset.play);
        media.src = link.href;
        media.controls = true;
        media.autoplay = true;
        media.setAttribute('playsinline', '');

        stage.replaceChildren(media);
        title.textContent = link.dataset.name;
        fallback.href = link.href;
        player.showModal();
    };

    document.querySelectorAll('[data-play]').forEach((link) =>
        link.addEventListener('click', (event) => {
            event.preventDefault();
            play(link);
        }),
    );
    player.querySelector('[data-player-close]').addEventListener('click', () => player.close());
    player.addEventListener('click', (event) => event.target === player && player.close());
    // Closing (also with Escape) stops playback and lets the browser drop the stream...
    player.addEventListener('close', () => stage.replaceChildren());
}

const lightbox = document.querySelector('[data-lightbox]');

if (lightbox) {
    const image = lightbox.querySelector('[data-lightbox-image]');
    const caption = lightbox.querySelector('[data-lightbox-caption]');

    document.querySelectorAll('[data-lightbox-open]').forEach((link) =>
        link.addEventListener('click', (event) => {
            event.preventDefault();
            image.src = link.href;
            image.alt = link.dataset.name;
            caption.textContent = link.dataset.name;
            lightbox.showModal();
        }),
    );

    // Anything but the image itself closes the view: the backdrop, the space around it, or the button...
    lightbox.addEventListener('click', (event) => event.target !== image && lightbox.close());
}
