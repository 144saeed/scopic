    import type { InlineIR } from '../ir/generated';

    export function renderInlines(inlines: readonly InlineIR[], parent: HTMLElement): void {
      for (const item of inlines) {
        switch (item.type) {
          case 'text':
            parent.appendChild(document.createTextNode(item.text));
            break;
          case 'emph': {
            const em = document.createElement('em');
            renderInlines(item.children, em);
            parent.appendChild(em);
            break;
          }
          case 'strong': {
            const strong = document.createElement('strong');
            renderInlines(item.children, strong);
            parent.appendChild(strong);
            break;
          }
          case 'code': {
            const code = document.createElement('code');
            code.className = 'sc-inline-code';
            code.textContent = item.text;
            parent.appendChild(code);
            break;
          }
          case 'unresolved': {
            const span = document.createElement('span');
            span.className = 'sc-unresolved';
            span.textContent = item.text;
            parent.appendChild(span);
            break;
          }
        }
      }
    }

    export function inlinesToPlainText(inlines: readonly InlineIR[]): string {
      return inlines
        .map((item) => {
          switch (item.type) {
            case 'text':
            case 'code':
            case 'unresolved':
              return item.text;
            case 'emph':
            case 'strong':
              return inlinesToPlainText(item.children);
          }
        })
        .join('');
    }
    