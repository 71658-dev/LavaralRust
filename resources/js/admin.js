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

    // Keeps a folded row's summary line in step with what is typed in it.
    const syncSummary = (row) => {
        const label = row.querySelector('[data-label]')?.value.trim();
        const kind = row.querySelector('[data-kind]');
        row.querySelector('[data-summary-label]').textContent = label || '—';
        row.querySelector('[data-summary-kind]').textContent = kind.options[kind.selectedIndex]?.text ?? '';
        row.querySelector('[data-summary-required]').hidden = !row.querySelector('[data-required]')?.checked;
    };

    editor.addEventListener('change', (event) => {
        const row = event.target.closest('[data-field-row]');
        if (!row) return;
        if (event.target.matches('[data-kind]')) {
            syncKindOptions(row);
        }
        syncSummary(row);
    });

    editor.addEventListener('input', (event) => {
        if (event.target.matches('[data-label]')) {
            syncSummary(event.target.closest('[data-field-row]'));
        }
    });

    // A folded row can't show the browser's message for a field it hides, so open it first.
    editor.addEventListener(
        'invalid',
        (event) => {
            const details = event.target.closest('[data-field-details]');
            if (details) details.open = true;
        },
        true,
    );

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
            box.append(document.querySelector(`[data-kind-icon="${kind}"]`).content.cloneNode(true));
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

document
    .querySelectorAll('[data-submit-on-change]')
    .forEach((control) => control.addEventListener('change', () => control.form.requestSubmit()));

const player = document.querySelector('[data-player]');
const lightbox = document.querySelector('[data-lightbox]');

const playFile = (file) => {
    const stage = player.querySelector('[data-player-stage]');
    const media = document.createElement(file.kind);
    media.src = file.url;
    media.controls = true;
    media.autoplay = true;
    media.setAttribute('playsinline', '');

    stage.replaceChildren(media);
    player.querySelector('[data-player-title]').textContent = file.name;
    player.querySelector('[data-player-open]').href = file.url;
    player.showModal();
};

const viewImage = (file) => {
    const image = lightbox.querySelector('[data-lightbox-image]');
    image.src = file.url;
    image.alt = file.name;
    lightbox.querySelector('[data-lightbox-caption]').textContent = file.name;
    lightbox.showModal();
};

if (player) {
    player.querySelector('[data-player-close]').addEventListener('click', () => player.close());
    player.addEventListener('click', (event) => event.target === player && player.close());
    // Closing (also with Escape) stops playback and lets the browser drop the stream...
    player.addEventListener('close', () => player.querySelector('[data-player-stage]').replaceChildren());
}

if (lightbox) {
    // Anything but the image itself closes the view: the backdrop, the space around it, or the button...
    lightbox.addEventListener('click', (event) => {
        if (!event.target.matches('[data-lightbox-image]')) lightbox.close();
    });
}

const browser = document.querySelector('[data-browser]');
const fileList = browser?.querySelector('[data-file-list]');

if (browser && fileList) {
    const files = [...fileList.querySelectorAll('[data-file]')];
    const info = browser.querySelector('[data-info]');
    const stage = browser.querySelector('[data-stage]');
    const views = browser.querySelector('[data-media-views]');
    const infoToggle = browser.querySelector('[data-info-toggle]');
    const field = (name) => info.querySelector(`[data-info-${name}]`);
    const openButton = field('open');
    const copyButton = info.querySelector('[data-copy-url]');
    const deleteForm = field('delete');
    let current = files[0];

    const preview = (file, poster) => {
        const { kind, url, name } = file.dataset;

        if (kind === 'image') {
            const image = document.createElement('img');
            image.src = url;
            image.alt = name;
            return image;
        }
        if (kind === 'video') {
            const video = document.createElement('video');
            video.src = poster ? `${url}#t=0.1` : url;
            video.preload = 'metadata';
            video.controls = !poster;
            video.muted = poster;
            video.setAttribute('playsinline', '');
            return video;
        }
        if (kind === 'audio' && !poster) {
            const box = document.createElement('div');
            box.className = 'stage-audio';
            box.append(file.querySelector('.file-wave svg').cloneNode(true));
            const audio = document.createElement('audio');
            audio.src = url;
            audio.controls = true;
            audio.preload = 'none';
            box.append(audio);
            return box;
        }
        return file.querySelector('.file-thumb > span:not(.file-badge)').cloneNode(true);
    };

    const select = (file, { focus = false } = {}) => {
        current = file;
        files.forEach((item) => item.setAttribute('aria-pressed', String(item === file)));
        if (focus) {
            file.focus();
            file.scrollIntoView({ block: 'nearest', inline: 'nearest' });
        }

        const data = file.dataset;
        field('preview').replaceChildren(preview(file, true));
        field('name').textContent = data.name;
        field('kind').textContent = data.kindLabel;
        field('size').textContent = data.size;
        field('mime').textContent = data.mime;
        field('added').textContent = data.added;
        field('uploader').textContent = data.uploader;
        field('url').value = data.url;
        openButton.href = data.url;
        openButton.textContent =
            data.kind === 'image'
                ? info.dataset.labelView
                : ['audio', 'video'].includes(data.kind)
                  ? info.dataset.labelPlay
                  : info.dataset.labelOpen;
        deleteForm.hidden = !data.delete;
        if (data.delete) deleteForm.action = data.delete;
        browser.querySelector('[data-selected-name]').textContent = data.name;

        if (['columns', 'gallery'].includes(browser.dataset.view)) {
            stage.replaceChildren(preview(file, false));
        }
    };

    const open = (file) => {
        const { kind, url, name } = file.dataset;
        if (kind === 'image' && lightbox) viewImage({ url, name });
        else if (['audio', 'video'].includes(kind) && player) playFile({ kind, url, name });
        else window.open(url, '_blank', 'noopener');
    };

    const show = (view) => {
        browser.dataset.view = view;
        views
            .querySelectorAll('[data-media-view]')
            .forEach((button) => button.setAttribute('aria-pressed', String(button.dataset.mediaView === view)));
        localStorage.setItem('media-view', view);
        stage.replaceChildren(['columns', 'gallery'].includes(view) ? preview(current, false) : '');
    };

    const showInfo = (visible) => {
        info.hidden = !visible;
        infoToggle.setAttribute('aria-pressed', String(visible));
        localStorage.setItem('media-info', visible ? 'shown' : 'hidden');
    };

    fileList.addEventListener('click', (event) => {
        const file = event.target.closest('[data-file]');
        if (file) select(file);
    });
    fileList.addEventListener('dblclick', (event) => {
        const file = event.target.closest('[data-file]');
        if (file) open(file);
    });
    // Arrow keys walk the files in order; a grid's Up and Down jump a whole row...
    fileList.addEventListener('keydown', (event) => {
        const index = files.indexOf(event.target.closest('[data-file]'));
        if (index < 0) return;

        const columns =
            browser.dataset.view === 'icons' ? getComputedStyle(fileList).gridTemplateColumns.split(' ').length : 1;
        const steps = {
            ArrowRight: 1,
            ArrowLeft: -1,
            ArrowDown: browser.dataset.view === 'gallery' ? 1 : columns,
            ArrowUp: browser.dataset.view === 'gallery' ? -1 : -columns,
        };
        if (event.key === ' ' || (event.key === 'Enter' && event.target === current)) {
            if (event.key === 'Enter') {
                event.preventDefault();
                open(current);
            }
            return;
        }
        if (!(event.key in steps)) return;

        event.preventDefault();
        const next = files[Math.min(files.length - 1, Math.max(0, index + steps[event.key]))];
        select(next, { focus: true });
    });

    openButton.addEventListener('click', (event) => {
        if (current.dataset.kind === 'image' || ['audio', 'video'].includes(current.dataset.kind)) {
            event.preventDefault();
            open(current);
        }
    });

    if (navigator.clipboard) {
        copyButton.hidden = false;
        copyButton.addEventListener('click', async () => {
            await navigator.clipboard.writeText(new URL(current.dataset.url, location.href).href);
            const label = copyButton.querySelector('span');
            const original = label.textContent;
            label.textContent = info.dataset.labelCopied;
            setTimeout(() => (label.textContent = original), 1500);
        });
    }

    views.hidden = false;
    infoToggle.hidden = false;
    views
        .querySelectorAll('[data-media-view]')
        .forEach((button) => button.addEventListener('click', () => show(button.dataset.mediaView)));
    infoToggle.addEventListener('click', () => showInfo(info.hidden));

    const saved = localStorage.getItem('media-view');
    show(['icons', 'list', 'columns', 'gallery'].includes(saved) ? saved : 'icons');
    showInfo(localStorage.getItem('media-info') !== 'hidden');
    select(current);
}

const csrfToken = () => document.querySelector('input[name="_token"]')?.value ?? '';

const uploadFiles = async (files) => {
    const body = new FormData();
    [...files].forEach((file) => body.append('files[]', file));
    const response = await fetch('/admin/media', {
        method: 'POST',
        body,
        headers: { Accept: 'application/json', 'X-CSRF-TOKEN': csrfToken() },
    });
    const payload = await response.json().catch(() => ({}));

    if (!response.ok) {
        const errors = Object.values(payload.errors ?? {}).flat();
        throw new Error(errors[0] ?? payload.message ?? '');
    }
    return payload.data;
};

// Images show in the text; anything else becomes a link to the file...
const markdownFor = (file) => {
    const name = file.original_name.replace(/[[\]]/g, '');
    const url = file.url.replace(/[ ()]/g, encodeURIComponent);
    return file.kind === 'image' ? `![${name.replace(/\.[^.]+$/, '')}](${url})` : `[${name}](${url})`;
};

const picker = document.querySelector('[data-file-picker]');
const editors = document.querySelectorAll('[data-md-editor]');

// One picker serves every editor on the page; it inserts into the editor that opened it...
const openPicker = (() => {
    if (!picker) return () => {};

    const list = picker.querySelector('[data-picker-list]');
    const status = picker.querySelector('[data-picker-status]');
    const search = picker.querySelector('[data-picker-search]');
    const more = picker.querySelector('[data-picker-more]');
    const upload = picker.querySelector('[data-picker-upload]');
    const text = picker.dataset;
    let onPick = () => {};
    let page = 1;
    let show = 'all';
    let request = 0;
    let timer;

    const item = (file) => {
        const li = document.createElement('li');
        const button = document.createElement('button');
        button.type = 'button';
        button.className = 'picker-item';
        const thumb = document.createElement('span');
        thumb.className = 'picker-thumb';

        if (file.kind === 'image') {
            const image = document.createElement('img');
            image.src = file.url;
            image.alt = '';
            image.loading = 'lazy';
            thumb.append(image);
        } else {
            const icon = document.createElement('span');
            icon.className = 'media-kind-icon';
            icon.dataset.kind = file.kind;
            icon.append(document.querySelector(`[data-kind-icon="${file.kind}"]`).content.cloneNode(true));
            thumb.append(icon);
        }

        const name = document.createElement('span');
        name.className = 'picker-name';
        name.textContent = file.original_name;
        name.title = file.original_name;
        button.append(thumb, name);
        button.addEventListener('click', () => pick([file]));
        li.append(button);
        return li;
    };

    const load = async ({ append = false } = {}) => {
        const id = ++request;
        page = append ? page + 1 : 1;
        if (!append) {
            list.replaceChildren();
            status.textContent = text.messageLoading;
        }

        const query = new URLSearchParams({ show, page: String(page) });
        if (search.value.trim()) query.set('search', search.value.trim());
        const response = await fetch(`/admin/media?${query}`, { headers: { Accept: 'application/json' } });
        if (id !== request) return;

        const { data, has_more } = await response.json();
        list.append(...data.map(item));
        status.textContent = list.children.length ? '' : text.messageEmpty;
        more.hidden = !has_more;
    };

    const pick = (files) => {
        picker.close();
        onPick(files);
    };

    search.addEventListener('input', () => {
        clearTimeout(timer);
        timer = setTimeout(load, 250);
    });
    search.addEventListener('keydown', (event) => event.key === 'Enter' && event.preventDefault());
    picker.querySelectorAll('[data-picker-show]').forEach((button) =>
        button.addEventListener('click', () => {
            show = button.dataset.pickerShow;
            picker
                .querySelectorAll('[data-picker-show]')
                .forEach((other) => other.setAttribute('aria-pressed', String(other === button)));
            load();
        }),
    );
    more.addEventListener('click', () => load({ append: true }));
    upload.addEventListener('change', async () => {
        if (!upload.files.length) return;
        status.textContent = text.messageUploading.replace(':count', String(upload.files.length));
        try {
            pick(await uploadFiles(upload.files));
        } catch (error) {
            status.textContent = error.message || text.messageFailed;
        } finally {
            upload.value = '';
        }
    });
    picker.querySelector('[data-picker-close]').addEventListener('click', () => picker.close());
    picker.addEventListener('click', (event) => event.target === picker && picker.close());

    return (callback) => {
        onPick = callback;
        picker.showModal();
        search.focus();
        load();
    };
})();

editors.forEach((editor) => {
    const input = editor.querySelector('[data-md-input]');
    const preview = editor.querySelector('[data-md-preview]');
    const toolbar = editor.querySelector('[data-md-toolbar]');
    const modes = editor.querySelector('[data-md-modes]');
    const status = editor.querySelector('[data-md-status]');
    const text = picker?.dataset ?? {};
    const words = editor.dataset;
    const helpText = editor.querySelector('[data-md-help]').textContent;

    // insertText keeps the browser's undo history; setRangeText is the fallback where it isn't supported...
    const replace = (start, end, value, select = [start + value.length, start + value.length]) => {
        input.focus();
        input.setSelectionRange(start, end);
        if (!document.execCommand('insertText', false, value)) {
            input.setRangeText(value, start, end, 'end');
            input.dispatchEvent(new Event('input', { bubbles: true }));
        }
        input.setSelectionRange(...select);
    };

    const wrap = (before, after, placeholder) => {
        const { selectionStart: start, selectionEnd: end, value } = input;
        const selected = value.slice(start, end) || placeholder;
        replace(start, end, before + selected + after, [
            start + before.length,
            start + before.length + selected.length,
        ]);
    };

    // Applies a prefix to every line the selection touches, or takes it away when all of them have it...
    const prefixLines = (prefix) => {
        const { value } = input;
        const start = value.lastIndexOf('\n', input.selectionStart - 1) + 1;
        let end = value.indexOf('\n', input.selectionEnd);
        if (end < 0) end = value.length;

        const lines = value.slice(start, end).split('\n');
        const strip = lines.every((line) => line.startsWith(prefix));
        const block = lines
            .map((line) => (strip ? line.slice(prefix.length) : prefix + line.replace(/^#+\s|^[-*]\s/, '')))
            .join('\n');
        replace(start, end, block, [start, start + block.length]);
    };

    const insertBlock = (markdown) => {
        const { selectionStart: start, selectionEnd: end, value } = input;
        const before = start > 0 && value[start - 1] !== '\n' ? '\n\n' : '';
        const after = value[end] && value[end] !== '\n' ? '\n\n' : '';
        replace(start, end, before + markdown + after);
    };

    const actions = {
        bold: () => wrap('**', '**', words.placeholderBold),
        italic: () => wrap('_', '_', words.placeholderItalic),
        heading: () => prefixLines('## '),
        list: () => prefixLines('- '),
        code: () => {
            const selected = input.value.slice(input.selectionStart, input.selectionEnd);
            if (selected.includes('\n')) wrap('```\n', '\n```', '');
            else wrap('`', '`', words.placeholderCode);
        },
        link: () => {
            const { selectionStart: start, selectionEnd: end, value } = input;
            const label = value.slice(start, end) || words.placeholderLink;
            const markdown = `[${label}](https://)`;
            replace(start, end, markdown, [start + label.length + 3, start + markdown.length - 1]);
        },
        file: () => {
            const range = [input.selectionStart, input.selectionEnd];
            openPicker((files) => {
                input.setSelectionRange(...range);
                insertBlock(files.map(markdownFor).join('\n\n'));
            });
        },
    };

    const uploadInto = async (files) => {
        if (!files.length) return;
        status.textContent = '';
        const range = [input.selectionStart, input.selectionEnd];
        input.setAttribute('aria-busy', 'true');
        editor.querySelector('[data-md-help]').textContent = (text.messageUploading ?? '').replace(
            ':count',
            String(files.length),
        );
        try {
            const uploaded = await uploadFiles(files);
            input.setSelectionRange(...range);
            insertBlock(uploaded.map(markdownFor).join('\n\n'));
        } catch (error) {
            status.textContent = error.message || text.messageFailed;
        } finally {
            input.removeAttribute('aria-busy');
            editor.querySelector('[data-md-help]').textContent = helpText;
        }
    };
    const setMode = async (mode) => {
        modes
            .querySelectorAll('[data-md-mode]')
            .forEach((button) => button.setAttribute('aria-pressed', String(button.dataset.mdMode === mode)));
        const previewing = mode === 'preview';
        toolbar.toggleAttribute('inert', previewing);
        toolbar.classList.toggle('opacity-50', previewing);
        input.hidden = previewing;
        preview.hidden = !previewing;
        if (!previewing) return input.focus();

        preview.style.minHeight = `${input.offsetHeight || 320}px`;
        preview.textContent = text.messageLoading ?? '';
        const body = new FormData();
        body.append('markdown', input.value);
        const response = await fetch('/admin/markdown-previews', {
            method: 'POST',
            body,
            headers: { Accept: 'text/html', 'X-CSRF-TOKEN': csrfToken() },
        }).catch(() => null);
        // The server sanitizes the HTML exactly as the public page does...
        if (response?.ok) preview.innerHTML = await response.text();
        else preview.textContent = text.messagePreviewFailed ?? '';
    };

    toolbar.addEventListener('click', (event) => {
        const button = event.target.closest('[data-md-action]');
        if (button) actions[button.dataset.mdAction]();
    });
    // Arrow keys move between toolbar buttons, as in any toolbar...
    toolbar.addEventListener('keydown', (event) => {
        const buttons = [...toolbar.querySelectorAll('button')];
        const index = buttons.indexOf(document.activeElement);
        const step = { ArrowRight: 1, ArrowLeft: -1 }[event.key];
        if (index < 0 || !step) return;
        event.preventDefault();
        buttons[(index + step + buttons.length) % buttons.length].focus();
    });
    input.addEventListener('keydown', (event) => {
        if (!(event.ctrlKey || event.metaKey) || event.altKey || event.shiftKey) return;
        const action = { b: 'bold', i: 'italic', k: 'link' }[event.key.toLowerCase()];
        if (!action) return;
        event.preventDefault();
        actions[action]();
    });
    modes
        .querySelectorAll('[data-md-mode]')
        .forEach((button) => button.addEventListener('click', () => setMode(button.dataset.mdMode)));

    input.addEventListener('dragover', (event) => {
        if (!event.dataTransfer?.types.includes('Files')) return;
        event.preventDefault();
        editor.toggleAttribute('data-dragging', true);
    });
    input.addEventListener('dragleave', () => editor.toggleAttribute('data-dragging', false));
    input.addEventListener('drop', (event) => {
        if (!event.dataTransfer?.files.length) return;
        event.preventDefault();
        editor.toggleAttribute('data-dragging', false);
        uploadInto(event.dataTransfer.files);
    });
    input.addEventListener('paste', (event) => {
        if (!event.clipboardData?.files.length) return;
        event.preventDefault();
        uploadInto(event.clipboardData.files);
    });

    toolbar.hidden = false;
    modes.hidden = false;
});

// An entry's media field shows a thumbnail of the chosen image.
document.addEventListener('change', (event) => {
    const select = event.target.closest('[data-media-select]');
    if (!select) return;

    const preview = select.parentElement.querySelector('[data-media-preview]');
    const url = select.selectedOptions[0]?.dataset.preview;
    preview.hidden = !url;
    if (url) preview.src = url;
    else preview.removeAttribute('src');
});

// Stacked on a narrow screen, the sidebar collapses to its brand row and a menu button.
const sidebar = document.querySelector('[data-admin-sidebar]');
const menuToggle = sidebar?.querySelector('[data-admin-menu-toggle]');

if (sidebar && menuToggle) {
    const setOpen = (open) => {
        sidebar.toggleAttribute('data-open', open);
        menuToggle.setAttribute('aria-expanded', String(open));
    };

    sidebar.setAttribute('data-collapsible', '');
    menuToggle.hidden = false;

    menuToggle.addEventListener('click', () => setOpen(!sidebar.hasAttribute('data-open')));

    document.addEventListener('keydown', (event) => {
        if (event.key === 'Escape' && sidebar.hasAttribute('data-open')) {
            setOpen(false);
            menuToggle.focus();
        }
    });
}

// A menu item's form shows only the target field its link type uses...
document.querySelectorAll('[data-link-form]').forEach((form) => {
    const type = form.querySelector('[data-link-type]');
    const sync = () =>
        form.querySelectorAll('[data-link-target]').forEach((field) => {
            field.hidden = field.dataset.linkTarget !== type.value;
        });
    type.addEventListener('change', sync);
    sync();
});
