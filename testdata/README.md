# testdata

`cfg83/`: a small test configuration (XML dump, format 2.18, 1C 8.3.25+), written for this project: 5 sections
(Продажи, Закупки, Склад, Финансы, НСИ), 4 catalogs, 4 documents. Used by the tests and for the «Read infobase» screenshots.

Load into an empty infobase (in a sandbox):

    1cv8 CREATEINFOBASE File=<dir>
    1cv8 DESIGNER /F<dir> /LoadConfigFromFiles <copy of cfg83> /UpdateDBCfg

`mxl/invoice.mxl`: a spreadsheet document (an invoice with sample goods, written for this project) in the XML form
of a template; «Files» opens it as a .mxl (screenshots, the kind is told by the content).
