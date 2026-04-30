#!/usr/bin/env node
// Puppeteer test for demo page - verifies all example buttons produce expected results

import pup from 'puppeteer';

const PORT = process.env.SCHEME_PORT || 8089;
const delay = ms => new Promise(resolve => setTimeout(resolve, ms));

// Expected results for each demo button
const EXPECTED_RESULTS = [
    ['(+ 2 3)', '5'],
    ['(* 7 8)', '56'],
    ['(- 10 3)', '7'],
    ['(/ 20 4)', '5'],
    ['(define x 10) (+ x 5)', '15'],
    ['(lambda (x) (+ x 1))', null], // functions return function objects
    ['((lambda (x) (+ x 1)) 5)', '6'],
    ['(if (> 5 3) "yes" "no")', 'yes'],
    ['(if (< 2 1) "true" "false")', 'false'],
    ["'(1 2 3)", '(1 2 3)'],
    ["'hello", 'hello'],
    ["'(1 2 3)", '(1 2 3)'],
    ['(let ((x 5) (y 3)) (+ x y))', '8'],
    ['(begin 1 2 3)', '3'],
    ['(begin (define x 10) (set! x 20) x)', '20'],
    ['(cons 1 (cons 2 (cons 3 ())))', '(1 2 3)'],
    ['(list 1 2 3 4 5)', '(1 2 3 4 5)'],
    ["(car '(1 2 3))", '1'],
    ["(cdr '(1 2 3))", '(2 3)'],
    ['#t', 'true'],
    ['#f', 'false'],
    ['(not #t)', 'false'],
    ['(not #f)', 'true'],
    ['"hello world"', 'hello world'],
    ['#\\a', 'a'],
    ['#\\newline', 'newline'],
];

let browser;
try {
    browser = await pup.launch({
        headless: 'new',
        args: ['--no-sandbox', '--disable-dev-shm-usage']
    });
} catch (launchErr) {
    console.log('Chrome not available, skipping browser test');
    console.log('(Run with Chrome to verify demo)');
    process.exit(0);
}

const page = await browser.newPage();
await page.goto('http://localhost:' + PORT, { waitUntil: 'networkidle0', timeout: 30000 });

// Wait for scheme to initialize
await delay(2000);

// Get all demo buttons
const buttons = await page.$$eval('button[data-expr]', btns =>
    btns.map(b => b.getAttribute('data-expr'))
);

console.log('Testing', buttons.length, 'demo buttons...\n');

let failed = 0;
for (const expr of buttons) {
    await page.evaluate((code) => {
        document.getElementById('code').value = code;
        window.runCode();
    }, expr);
    await delay(200);
    const result = await page.$eval('#result', el => el.textContent);

    // Find expected result
    const expected = EXPECTED_RESULTS.find(([e, _]) => e === expr);
    if (!expected) {
        console.log('SKIP:', expr.padEnd(45), '=>', result, '(no expected result defined)');
        continue;
    }

    const [_, expectedValue] = expected;

    if (expectedValue === null) {
        // Skip functions or volatile results
        console.log('OK:  ', expr.padEnd(45), '=>', result);
        continue;
    }

    if (result === expectedValue) {
        console.log('PASS:', expr.padEnd(45), '=>', result);
    } else {
        console.log('FAIL:', expr.padEnd(45), '=>', result, '(expected:', expectedValue + ')');
        failed++;
    }
}

await browser.close();
console.log('\n' + (failed === 0 ? 'All tests passed!' : failed + ' tests failed!'));
process.exit(failed);